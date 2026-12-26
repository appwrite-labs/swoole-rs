# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `df3c19d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,751 | 0.8713× | 0.89× | ✅ |
| echo-1k | 16,820 | 18,697 | 0.8996× | 0.91× | ✅ |
| json | 21,980 | 23,618 | 0.9306× | 0.95× | ✅ |
| service-health | 16,348 | 18,369 | 0.8900× | 0.91× | ✅ |
| websocket | 6,805 | 8,489 | 0.8016× | 0.82× | ✅ |
| timer | 184,153 | 274,576 | 0.6707× | 0.75× | ✅ |
| app | 128,611 | 139,555 | 0.9216× | 0.92× | ✅ |
| http2 | 19,078 | 21,457 | 0.8892× | 0.9× | ✅ |
| table | 221,004 | 245,934 | 0.8986× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,994 | 33,351 | 0.9893× | 0.98× | ✅ |
| mysql | 50,582 | 51,617 | 0.9800× | 0.97× | ✅ |
| http-client | 34,434 | 37,476 | 0.9188× | 0.93× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,791 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.96× | ✅ |
| tcp-eof | 4,981 | 10,397 | 0.4791× | 0.5× | ✅ |
| udp | 7,503 | 8,163 | 0.9191× | 0.95× | ✅ |
| connect | 18,290 | 20,399 | 0.8966× | 0.89714× | ✅ |
| https | 106,566 | 109,080 | 0.9770× | 0.98× | ✅ |
| wss | 101,920 | 105,049 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,698 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,775 | 16,802 | 0.9389× | 0.94295× | ✅ |
| http2-concurrent | 359,203 | 426,767 | 0.8417× | 0.85× | ✅ |
| websocket-64k | 84,755 | 159,959 | 0.5299× | 0.54× | ✅ |
| websocket-fragmented | 10,849 | 16,774 | 0.6468× | 0.67× | ✅ |
| upload | 416,845 | 1,260,398 | 0.3307× | 0.34× | ✅ |
| static | 33,463 | 64,606 | 0.5180× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,960 | 21,502 | 0.9283× | 0.93× | ✅ |
| pgsql | 23,112 | 26,629 | 0.8679× | 0.88× | ✅ |
| sqlite | 23,513 | 25,848 | 0.9097× | 0.92× | ✅ |
| curl | 83,694 | 87,712 | 0.9542× | 0.96× | ✅ |
| dns | 229,345 | 234,175 | 0.9794× | 0.99× | ✅ |
| file | 103,588 | 129,506 | 0.7999× | 0.79× | ✅ |

Geometric mean 0.8324×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
