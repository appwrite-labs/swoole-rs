# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `df3c19d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,751 | 0.8713× | 0.89× | ✅ |
| echo-1k | 16,820 | 18,701 | 0.8994× | 0.91× | ✅ |
| json | 21,980 | 23,606 | 0.9311× | 0.95× | ✅ |
| service-health | 16,348 | 18,369 | 0.8900× | 0.91× | ✅ |
| websocket | 6,805 | 8,485 | 0.8020× | 0.82× | ✅ |
| timer | 184,132 | 274,518 | 0.6707× | 0.75× | ✅ |
| app | 128,621 | 139,548 | 0.9217× | 0.92× | ✅ |
| http2 | 19,076 | 21,457 | 0.8890× | 0.9× | ✅ |
| table | 221,520 | 245,931 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,994 | 33,355 | 0.9892× | 0.98× | ✅ |
| mysql | 50,582 | 51,604 | 0.9802× | 0.97× | ✅ |
| http-client | 34,437 | 37,462 | 0.9192× | 0.93× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,791 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,968 | 0.9276× | 0.96× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.5× | ✅ |
| udp | 7,504 | 8,163 | 0.9193× | 0.95× | ✅ |
| connect | 18,290 | 20,399 | 0.8966× | 0.89714× | ✅ |
| https | 106,566 | 109,072 | 0.9770× | 0.98× | ✅ |
| wss | 101,920 | 105,049 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,698 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,774 | 16,806 | 0.9386× | 0.94295× | ✅ |
| http2-concurrent | 359,667 | 426,769 | 0.8428× | 0.85× | ✅ |
| websocket-64k | 84,755 | 159,963 | 0.5298× | 0.54× | ✅ |
| websocket-fragmented | 10,854 | 16,771 | 0.6472× | 0.67× | ✅ |
| upload | 416,849 | 1,260,405 | 0.3307× | 0.34× | ✅ |
| static | 33,499 | 64,642 | 0.5182× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,960 | 21,502 | 0.9283× | 0.93× | ✅ |
| pgsql | 23,105 | 26,651 | 0.8669× | 0.88× | ✅ |
| sqlite | 23,513 | 25,857 | 0.9093× | 0.92× | ✅ |
| curl | 83,549 | 87,707 | 0.9526× | 0.96× | ✅ |
| dns | 229,512 | 233,584 | 0.9826× | 0.99× | ✅ |
| file | 103,585 | 129,518 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8326×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
