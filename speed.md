# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `df3c19d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,747 | 0.8715× | 0.89× | ✅ |
| echo-1k | 16,820 | 18,697 | 0.8996× | 0.91× | ✅ |
| json | 21,980 | 23,609 | 0.9310× | 0.95× | ✅ |
| service-health | 16,348 | 18,369 | 0.8900× | 0.91× | ✅ |
| websocket | 6,805 | 8,489 | 0.8016× | 0.82× | ✅ |
| timer | 184,192 | 274,529 | 0.6709× | 0.75× | ✅ |
| app | 128,544 | 139,560 | 0.9211× | 0.92× | ✅ |
| http2 | 19,076 | 21,457 | 0.8890× | 0.9× | ✅ |
| table | 221,520 | 245,931 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,999 | 33,356 | 0.9893× | 0.98× | ✅ |
| mysql | 50,578 | 51,608 | 0.9800× | 0.97× | ✅ |
| http-client | 34,439 | 37,458 | 0.9194× | 0.93× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,795 | 181,507 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.96× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.5× | ✅ |
| udp | 7,504 | 8,163 | 0.9192× | 0.95× | ✅ |
| connect | 18,294 | 20,395 | 0.8970× | 0.89714× | ✅ |
| https | 106,570 | 109,083 | 0.9770× | 0.98× | ✅ |
| wss | 101,918 | 105,059 | 0.9701× | 0.97× | ✅ |
| atomic | 50,845 | 51,698 | 0.9835× | 0.98× | ✅ |
| process-mode | 15,775 | 16,804 | 0.9387× | 0.94295× | ✅ |
| http2-concurrent | 359,198 | 426,772 | 0.8417× | 0.85× | ✅ |
| websocket-64k | 84,751 | 159,963 | 0.5298× | 0.54× | ✅ |
| websocket-fragmented | 10,849 | 16,771 | 0.6469× | 0.67× | ✅ |
| upload | 416,850 | 1,260,398 | 0.3307× | 0.34× | ✅ |
| static | 33,546 | 64,689 | 0.5186× | 0.52× | ✅ |
| client | 18,755 | 20,189 | 0.9290× | 0.93× | ✅ |
| socket | 19,960 | 21,502 | 0.9283× | 0.93× | ✅ |
| pgsql | 23,109 | 26,642 | 0.8674× | 0.88× | ✅ |
| sqlite | 23,513 | 25,848 | 0.9097× | 0.92× | ✅ |
| curl | 83,609 | 87,641 | 0.9540× | 0.96× | ✅ |
| dns | 229,333 | 233,806 | 0.9809× | 0.99× | ✅ |
| file | 103,583 | 129,510 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8326×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
