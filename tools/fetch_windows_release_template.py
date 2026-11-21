"""Fetch only Windows Release export templates from Godot 4.7.2 .tpz via chunked HTTP Range."""

from __future__ import annotations

import concurrent.futures
import os
import struct
import sys
import threading
import time
import urllib.error
import urllib.request
import zlib
from pathlib import Path

TARGET_URL = (
    "https://github.com/godotengine/godot/releases/download/4.7.2-stable/"
    "Godot_v4.7.2-stable_export_templates.tpz"
)
DEST_DIR = Path(r"F:\work\PersonalProject\PaceSpirit\export_templates\4.7.2.stable")
TARGET_BASENAMES = {
    "windows_release_x86_64.exe",
    "windows_release_x86_64_console.exe",
    "version.txt",
}
USER_AGENT = "PaceSpirit-TemplateFetcher/2.0"
EOCD_TAIL_BYTES = 65557
CHUNK_SIZE = 2 * 1024 * 1024  # 2 MiB
MAX_WORKERS = 4
REQUEST_TIMEOUT_SEC = 25
MAX_RETRIES = 4


class RangeDownloadStats:
    def __init__(self) -> None:
        self._lock = threading.Lock()
        self.bytes_downloaded = 0
        self.requests = 0

    def add(self, nbytes: int) -> None:
        with self._lock:
            self.bytes_downloaded += nbytes
            self.requests += 1


def log(msg: str) -> None:
    print(msg, flush=True)


def http_range_get(
    url: str,
    start: int,
    end: int,
    stats: RangeDownloadStats,
    timeout: int = REQUEST_TIMEOUT_SEC,
) -> tuple[bytes, str, dict[str, str]]:
    req = urllib.request.Request(
        url,
        headers={
            "User-Agent": USER_AGENT,
            "Range": f"bytes={start}-{end}",
            "Accept-Encoding": "identity",
        },
        method="GET",
    )
    with urllib.request.urlopen(req, timeout=timeout) as resp:
        status = getattr(resp, "status", resp.getcode())
        if status != 206:
            raise RuntimeError(
                f"Expected HTTP 206 Partial Content for Range bytes={start}-{end}, got HTTP {status}"
            )
        expected_len = end - start + 1
        data = resp.read()
        if len(data) != expected_len:
            raise RuntimeError(
                f"Short read for Range bytes={start}-{end}: expected {expected_len}, got {len(data)}"
            )
        stats.add(len(data))
        headers = {k.lower(): v for k, v in resp.headers.items()}
        return data, resp.geturl(), headers


def probe_remote_zip(url: str, stats: RangeDownloadStats) -> tuple[str, int]:
    data, final_url, headers = http_range_get(url, 0, 0, stats)
    if len(data) != 1:
        raise RuntimeError(f"Range probe returned {len(data)} bytes instead of 1")
    content_range = headers.get("content-range", "")
    if "/" not in content_range:
        raise RuntimeError(f"Missing total size in Content-Range header: {content_range!r}")
    total_str = content_range.rsplit("/", 1)[1].strip()
    if total_str == "*":
        raise RuntimeError("Server returned unknown total size '*' in Content-Range")
    return final_url, int(total_str)


def parse_zip64_extra(
    extra: bytes, uncomp_size: int, comp_size: int, local_offset: int
) -> tuple[int, int, int]:
    pos = 0
    while pos + 4 <= len(extra):
        header_id, data_size = struct.unpack_from("<HH", extra, pos)
        pos += 4
        if header_id == 0x0001:
            z64 = extra[pos : pos + data_size]
            zpos = 0
            if uncomp_size == 0xFFFFFFFF and zpos + 8 <= len(z64):
                (uncomp_size,) = struct.unpack_from("<Q", z64, zpos)
                zpos += 8
            if comp_size == 0xFFFFFFFF and zpos + 8 <= len(z64):
                (comp_size,) = struct.unpack_from("<Q", z64, zpos)
                zpos += 8
            if local_offset == 0xFFFFFFFF and zpos + 8 <= len(z64):
                (local_offset,) = struct.unpack_from("<Q", z64, zpos)
                zpos += 8
            break
        pos += data_size
    return uncomp_size, comp_size, local_offset


def find_central_directory(
    final_url: str, total_size: int, stats: RangeDownloadStats
) -> tuple[int, int, int]:
    tail_len = min(EOCD_TAIL_BYTES, total_size)
    tail_start = total_size - tail_len
    tail, _, _ = http_range_get(final_url, tail_start, total_size - 1, stats)

    eocd_sig = b"PK\x05\x06"
    idx = len(tail) - 22
    eocd_pos = -1
    while idx >= 0:
        found = tail.rfind(eocd_sig, 0, idx + 4)
        if found == -1:
            break
        if found + 22 <= len(tail):
            comment_len = struct.unpack_from("<H", tail, found + 20)[0]
            if found + 22 + comment_len == len(tail):
                eocd_pos = found
                break
        idx = found - 1

    if eocd_pos < 0:
        raise RuntimeError("Could not locate ZIP End of Central Directory (EOCD)")

    (
        _disk_num,
        _cd_disk,
        _disk_entries,
        total_entries,
        cd_size,
        cd_offset,
        _comment_len,
    ) = struct.unpack_from("<HHHHIIH", tail, eocd_pos + 4)

    need_zip64 = (
        total_entries == 0xFFFF or cd_size == 0xFFFFFFFF or cd_offset == 0xFFFFFFFF
    )
    if eocd_pos >= 20 and tail[eocd_pos - 20 : eocd_pos - 16] == b"PK\x06\x07":
        need_zip64 = True
        (_z64_disk, z64_eocd_offset, _z64_total_disks) = struct.unpack_from(
            "<IQI", tail, eocd_pos - 16
        )
        z64_rec, _, _ = http_range_get(
            final_url, z64_eocd_offset, z64_eocd_offset + 55, stats
        )
        if z64_rec[:4] != b"PK\x06\x06":
            raise RuntimeError("Invalid ZIP64 EOCD record signature")
        (
            _rec_size,
            _ver_made,
            _ver_need,
            _d_num,
            _cd_d,
            _d_entries,
            total_entries,
            cd_size,
            cd_offset,
        ) = struct.unpack_from("<QHHIIQQQQ", z64_rec, 4)
    elif need_zip64:
        raise RuntimeError("ZIP64 sentinel values present without ZIP64 EOCD Locator")

    return cd_offset, cd_size, total_entries


def parse_central_directory(cd_bytes: bytes) -> list[dict[str, object]]:
    entries: list[dict[str, object]] = []
    pos = 0
    while pos < len(cd_bytes):
        if cd_bytes[pos : pos + 4] != b"PK\x01\x02":
            raise RuntimeError(f"Unexpected Central Directory signature at offset {pos}")
        (
            _ver_made,
            _ver_need,
            flags,
            comp_method,
            _mod_time,
            _mod_date,
            crc32,
            comp_size,
            uncomp_size,
            fname_len,
            extra_len,
            comment_len,
            _disk_start,
            _int_attr,
            _ext_attr,
            local_offset,
        ) = struct.unpack_from("<HHHHHHIIIHHHHHII", cd_bytes, pos + 4)
        pos += 46
        raw_name = cd_bytes[pos : pos + fname_len]
        pos += fname_len
        extra = cd_bytes[pos : pos + extra_len]
        pos += extra_len
        pos += comment_len

        encoding = "utf-8" if (flags & 0x0800) else "cp437"
        name = raw_name.decode(encoding)
        uncomp_size, comp_size, local_offset = parse_zip64_extra(
            extra, uncomp_size, comp_size, local_offset
        )
        entries.append(
            {
                "name": name,
                "comp_method": comp_method,
                "crc32": crc32,
                "comp_size": comp_size,
                "uncomp_size": uncomp_size,
                "local_offset": local_offset,
            }
        )
    return entries


def file_matches_crc(path: Path, expected_size: int, expected_crc: int) -> bool:
    if not path.is_file() or path.stat().st_size != expected_size:
        return False
    crc = 0
    with path.open("rb") as fh:
        while True:
            buf = fh.read(1024 * 1024)
            if not buf:
                break
            crc = zlib.crc32(buf, crc)
    return (crc & 0xFFFFFFFF) == expected_crc


def download_chunk_with_retries(
    url_holder: dict[str, object],
    chunk_idx: int,
    start: int,
    end: int,
    stats: RangeDownloadStats,
) -> tuple[int, bytes]:
    last_exc: Exception | None = None
    url_lock: threading.Lock = url_holder["lock"]  # type: ignore[assignment]

    for attempt in range(MAX_RETRIES + 1):
        with url_lock:
            current_url = str(url_holder["url"])
        try:
            data, _, _ = http_range_get(current_url, start, end, stats)
            return chunk_idx, data
        except urllib.error.HTTPError as exc:
            last_exc = exc
            if exc.code in (403, 410) or attempt >= 1:
                with url_lock:
                    try:
                        new_url, _ = probe_remote_zip(TARGET_URL, stats)
                        url_holder["url"] = new_url
                    except Exception:
                        pass
        except Exception as exc:
            last_exc = exc

        if attempt < MAX_RETRIES:
            time.sleep(min(2**attempt, 8))

    raise RuntimeError(
        f"Chunk {chunk_idx} ({start}-{end}) failed after {MAX_RETRIES + 1} attempts: {last_exc}"
    )


def download_payload_chunked(
    url_holder: dict[str, object],
    basename: str,
    payload_start: int,
    comp_size: int,
    stats: RangeDownloadStats,
) -> bytes:
    if comp_size == 0:
        return b""

    if comp_size <= CHUNK_SIZE:
        _, payload = download_chunk_with_retries(
            url_holder, 0, payload_start, payload_start + comp_size - 1, stats
        )
        log(
            f"[PROGRESS] {basename}: {comp_size / (1024 * 1024):.2f} / "
            f"{comp_size / (1024 * 1024):.2f} MiB (100.0%)"
        )
        return payload

    ranges: list[tuple[int, int, int]] = []
    offset = 0
    idx = 0
    while offset < comp_size:
        c_end = min(offset + CHUNK_SIZE, comp_size) - 1
        ranges.append((idx, payload_start + offset, payload_start + c_end))
        offset += CHUNK_SIZE
        idx += 1

    chunks: list[bytes | None] = [None] * len(ranges)
    completed_bytes = 0
    total_mib = comp_size / (1024 * 1024)
    t0 = time.monotonic()

    with concurrent.futures.ThreadPoolExecutor(max_workers=MAX_WORKERS) as pool:
        futures = [
            pool.submit(
                download_chunk_with_retries,
                url_holder,
                c_idx,
                c_start,
                c_end,
                stats,
            )
            for c_idx, c_start, c_end in ranges
        ]
        for fut in concurrent.futures.as_completed(futures):
            c_idx, chunk_data = fut.result()
            chunks[c_idx] = chunk_data
            completed_bytes += len(chunk_data)
            elapsed = max(time.monotonic() - t0, 0.001)
            done_mib = completed_bytes / (1024 * 1024)
            pct = (completed_bytes / comp_size) * 100.0
            rate = done_mib / elapsed
            log(
                f"[PROGRESS] {basename}: {done_mib:.2f} / {total_mib:.2f} MiB "
                f"({pct:.1f}%) @ {rate:.2f} MiB/s"
            )

    return b"".join(chunk for chunk in chunks if chunk is not None)


def extract_entry(
    url_holder: dict[str, object],
    entry: dict[str, object],
    dest_dir: Path,
    stats: RangeDownloadStats,
) -> Path:
    local_offset = int(entry["local_offset"])
    comp_size = int(entry["comp_size"])
    uncomp_size = int(entry["uncomp_size"])
    expected_crc = int(entry["crc32"])
    comp_method = int(entry["comp_method"])
    name = str(entry["name"])
    basename = name.rstrip("/").rsplit("/", 1)[-1]
    out_path = dest_dir / basename

    if file_matches_crc(out_path, uncomp_size, expected_crc):
        log(
            f"[SKIP] {basename} already exists and matches CRC32=0x{expected_crc:08x} "
            f"({uncomp_size:,} B)"
        )
        return out_path

    current_url = str(url_holder["url"])
    lfh, _, _ = http_range_get(current_url, local_offset, local_offset + 29, stats)
    if lfh[:4] != b"PK\x03\x04":
        raise RuntimeError(f"Invalid Local File Header signature for {name}")
    lfh_fname_len, lfh_extra_len = struct.unpack_from("<HH", lfh, 26)
    payload_start = local_offset + 30 + lfh_fname_len + lfh_extra_len

    log(
        f"[FETCH] {basename}: compressed={comp_size:,} B ({comp_size / (1024 * 1024):.2f} MiB), "
        f"uncompressed={uncomp_size:,} B"
    )
    payload = download_payload_chunked(url_holder, basename, payload_start, comp_size, stats)

    if comp_method == 0:
        data = payload
    elif comp_method == 8:
        decomp = zlib.decompressobj(-15)
        data = decomp.decompress(payload) + decomp.flush()
    else:
        raise RuntimeError(f"Unsupported compression method {comp_method} for {name}")

    if len(data) != uncomp_size:
        raise RuntimeError(
            f"Size mismatch for {basename}: expected {uncomp_size}, got {len(data)}"
        )

    actual_crc = zlib.crc32(data) & 0xFFFFFFFF
    if actual_crc != expected_crc:
        raise RuntimeError(
            f"CRC32 mismatch for {basename}: expected 0x{expected_crc:08x}, got 0x{actual_crc:08x}"
        )

    dest_dir.mkdir(parents=True, exist_ok=True)
    tmp_path = dest_dir / f".{basename}.tmp"
    tmp_path.write_bytes(data)
    os.replace(tmp_path, out_path)
    log(
        f"[OK] {name} -> {out_path} | compressed={comp_size:,} B | extracted={len(data):,} B | crc32=0x{actual_crc:08x}"
    )
    return out_path


def main() -> int:
    stats = RangeDownloadStats()
    log(f"Probing {TARGET_URL} ...")
    final_url, total_size = probe_remote_zip(TARGET_URL, stats)
    log(f"Resolved URL: {final_url}")
    log(f"Remote .tpz size: {total_size:,} bytes ({total_size / (1024 * 1024):.2f} MiB)")

    cd_offset, cd_size, total_entries = find_central_directory(
        final_url, total_size, stats
    )
    log(
        f"Central Directory: offset={cd_offset:,}, size={cd_size:,}, entries={total_entries}"
    )
    cd_bytes, _, _ = http_range_get(final_url, cd_offset, cd_offset + cd_size - 1, stats)
    entries = parse_central_directory(cd_bytes)

    matched: dict[str, dict[str, object]] = {}
    for entry in entries:
        name = str(entry["name"])
        if name.endswith("/"):
            continue
        basename = name.rsplit("/", 1)[-1]
        if basename in TARGET_BASENAMES:
            matched[basename] = entry

    missing = sorted(TARGET_BASENAMES - set(matched.keys()))
    if missing:
        raise RuntimeError(f"Missing expected template entries in .tpz: {missing}")

    url_holder: dict[str, object] = {"url": final_url, "lock": threading.Lock()}
    for basename in sorted(matched.keys()):
        extract_entry(url_holder, matched[basename], DEST_DIR, stats)

    ratio = (stats.bytes_downloaded / total_size) * 100.0 if total_size else 0.0
    log(
        f"Summary: downloaded {stats.bytes_downloaded:,} bytes ({stats.bytes_downloaded / (1024 * 1024):.2f} MiB) "
        f"across {stats.requests} Range requests vs {total_size:,} bytes full .tpz ({ratio:.2f}%)."
    )
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (RuntimeError, urllib.error.URLError, OSError, zlib.error) as exc:
        print(f"[ERROR] {exc}", file=sys.stderr, flush=True)
        raise SystemExit(1)
