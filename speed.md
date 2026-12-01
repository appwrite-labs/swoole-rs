# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6804934` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,018 | 15,796 | 0.8875× | 0.89× | ✅ |
| echo-1k | 17,067 | 18,762 | 0.9097× | 0.91× | ✅ |
| json | 22,331 | 23,703 | 0.9421× | 0.95× | ✅ |
| service-health | 16,610 | 18,353 | 0.9050× | 0.91× | ✅ |
| websocket | 6,961 | 8,495 | 0.8194× | 0.81× | ✅ |
| timer | 206,015 | 328,338 | 0.6274× | 0.63× | ✅ |
| app | 130,690 | 141,713 | 0.9222× | 0.92× | ✅ |
| http2 | 19,997 | 21,366 | 0.9359× | 0.92× | ✅ |
| table | 224,101 | 247,158 | 0.9067× | 0.91× | ✅ |
| channel | 92,206 | 101,630 | 0.9073× | 0.9× | ✅ |
| task | 33,022 | 33,468 | 0.9867× | 0.98× | ✅ |
| mysql | 50,830 | 52,168 | 0.9744× | 0.97× | ✅ |
| http-client | 35,570 | 37,698 | 0.9436× | 0.93× | ✅ |
| gzip | 194,440 | 197,424 | 0.9849× | 0.99× | ✅ |
| websocket-deflate | 180,131 | 181,596 | 0.9919× | 0.99× | ✅ |
| tcp-length | 4,803 | 4,922 | 0.9759× | 0.96× | ✅ |
| tcp-eof | 5,256 | 10,365 | 0.5071× | 0.5× | ✅ |
| udp | 7,720 | 8,114 | 0.9515× | 0.95× | ✅ |
| connect | 18,400 | 20,597 | 0.8933× | 0.89× | ✅ |
| https | 106,842 | 109,367 | 0.9769× | 0.98× | ✅ |
| wss | 102,058 | 105,243 | 0.9697× | 0.97× | ✅ |
| atomic | 51,127 | 51,706 | 0.9888× | 0.98× | ✅ |
| process-mode | 15,958 | 17,839 | 0.8946× | 0.89× | ✅ |
| http2-concurrent | 364,672 | 422,462 | 0.8632× | 0.85× | ✅ |
| websocket-64k | 90,289 | 160,003 | 0.5643× | 0.57× | ✅ |
| websocket-fragmented | 11,360 | 17,410 | 0.6525× | 0.65× | ✅ |
| upload | 417,643 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,305 | 64,845 | 0.5136× | 0.52× | ✅ |
| client | 19,014 | 20,469 | 0.9289× | 0.93× | ✅ |
| socket | 20,218 | 21,776 | 0.9284× | 0.93× | ✅ |
| pgsql | 23,300 | 25,376 | 0.9182× | 0.92× | ✅ |
| sqlite | 23,889 | 25,914 | 0.9219× | 0.92× | ✅ |
| curl | 84,277 | 88,033 | 0.9573× | 0.96× | ✅ |
| dns | 231,034 | 234,703 | 0.9844× | 0.99× | ✅ |
| file | 110,595 | 140,055 | 0.7897× | 0.79× | ✅ |

Geometric mean 0.8407×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
