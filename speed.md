# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `df3c19d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,751 | 0.8713× | 0.89× | ✅ |
| echo-1k | 16,820 | 18,701 | 0.8994× | 0.91× | ✅ |
| json | 21,980 | 23,619 | 0.9306× | 0.95× | ✅ |
| service-health | 16,344 | 18,372 | 0.8896× | 0.91× | ✅ |
| websocket | 6,801 | 8,485 | 0.8014× | 0.82× | ✅ |
| timer | 184,168 | 274,517 | 0.6709× | 0.75× | ✅ |
| app | 128,576 | 139,559 | 0.9213× | 0.92× | ✅ |
| http2 | 19,081 | 21,457 | 0.8893× | 0.9× | ✅ |
| table | 221,008 | 245,931 | 0.8987× | 0.91× | ✅ |
| channel | 92,176 | 101,709 | 0.9063× | 0.9× | ✅ |
| task | 32,994 | 33,347 | 0.9894× | 0.98× | ✅ |
| mysql | 50,578 | 51,607 | 0.9801× | 0.97× | ✅ |
| http-client | 34,438 | 37,473 | 0.9190× | 0.93× | ✅ |
| gzip | 194,367 | 197,583 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,795 | 181,507 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.96× | ✅ |
| tcp-eof | 4,981 | 10,397 | 0.4791× | 0.5× | ✅ |
| udp | 7,503 | 8,163 | 0.9192× | 0.95× | ✅ |
| connect | 18,290 | 20,399 | 0.8966× | 0.89714× | ✅ |
| https | 106,561 | 109,080 | 0.9769× | 0.98× | ✅ |
| wss | 101,911 | 105,049 | 0.9701× | 0.97× | ✅ |
| atomic | 50,849 | 51,698 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,775 | 16,802 | 0.9389× | 0.94295× | ✅ |
| http2-concurrent | 359,072 | 426,767 | 0.8414× | 0.85× | ✅ |
| websocket-64k | 84,757 | 159,959 | 0.5299× | 0.54× | ✅ |
| websocket-fragmented | 10,849 | 16,774 | 0.6468× | 0.67× | ✅ |
| upload | 416,845 | 1,260,400 | 0.3307× | 0.34× | ✅ |
| static | 33,546 | 64,689 | 0.5186× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,960 | 21,502 | 0.9283× | 0.93× | ✅ |
| pgsql | 23,109 | 26,653 | 0.8670× | 0.88× | ✅ |
| sqlite | 23,513 | 25,857 | 0.9093× | 0.92× | ✅ |
| curl | 83,657 | 87,787 | 0.9530× | 0.96× | ✅ |
| dns | 229,456 | 233,933 | 0.9809× | 0.99× | ✅ |
| file | 103,586 | 129,521 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8324×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
