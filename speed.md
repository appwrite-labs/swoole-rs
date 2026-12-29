# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7cb1549` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,723 | 15,747 | 0.8715× | 0.88× | ✅ |
| echo-1k | 16,820 | 18,697 | 0.8996× | 0.9× | ✅ |
| json | 21,979 | 23,618 | 0.9306× | 0.94× | ✅ |
| service-health | 16,348 | 18,369 | 0.8900× | 0.89× | ✅ |
| websocket | 6,805 | 8,487 | 0.8019× | 0.81× | ✅ |
| timer | 184,275 | 274,539 | 0.6712× | 0.68× | ✅ |
| app | 128,584 | 139,543 | 0.9215× | 0.92× | ✅ |
| http2 | 19,080 | 21,456 | 0.8893× | 0.89× | ✅ |
| table | 221,008 | 245,931 | 0.8987× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,994 | 33,359 | 0.9891× | 0.98× | ✅ |
| mysql | 50,578 | 51,608 | 0.9800× | 0.97× | ✅ |
| http-client | 34,437 | 37,458 | 0.9193× | 0.92× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,795 | 181,507 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.93× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.48× | ✅ |
| udp | 7,503 | 8,163 | 0.9191× | 0.92× | ✅ |
| connect | 18,290 | 20,399 | 0.8966× | 0.89714× | ✅ |
| https | 106,566 | 109,072 | 0.9770× | 0.98× | ✅ |
| wss | 101,920 | 105,049 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,698 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,779 | 16,802 | 0.9391× | 0.94× | ✅ |
| http2-concurrent | 358,887 | 426,763 | 0.8410× | 0.85× | ✅ |
| websocket-64k | 84,755 | 159,960 | 0.5299× | 0.53× | ✅ |
| websocket-fragmented | 10,849 | 16,774 | 0.6468× | 0.65× | ✅ |
| upload | 416,846 | 1,260,398 | 0.3307× | 0.34× | ✅ |
| static | 33,492 | 64,606 | 0.5184× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,960 | 21,502 | 0.9283× | 0.93× | ✅ |
| pgsql | 23,111 | 26,643 | 0.8674× | 0.87× | ✅ |
| sqlite | 23,513 | 25,848 | 0.9097× | 0.91× | ✅ |
| curl | 83,848 | 87,774 | 0.9553× | 0.96× | ✅ |
| dns | 229,612 | 233,561 | 0.9831× | 0.99× | ✅ |
| file | 103,597 | 129,508 | 0.7999× | 0.79× | ✅ |

Geometric mean 0.8326×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
