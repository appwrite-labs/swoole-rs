# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `df3c19d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,719 | 15,751 | 0.8710× | 0.89× | ✅ |
| echo-1k | 16,815 | 18,701 | 0.8992× | 0.91× | ✅ |
| json | 21,980 | 23,606 | 0.9311× | 0.95× | ✅ |
| service-health | 16,348 | 18,372 | 0.8898× | 0.91× | ✅ |
| websocket | 6,805 | 8,485 | 0.8020× | 0.82× | ✅ |
| timer | 184,263 | 274,571 | 0.6711× | 0.75× | ✅ |
| app | 128,596 | 139,541 | 0.9216× | 0.92× | ✅ |
| http2 | 19,081 | 21,455 | 0.8893× | 0.9× | ✅ |
| table | 221,520 | 245,931 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,709 | 0.9063× | 0.9× | ✅ |
| task | 32,998 | 33,347 | 0.9895× | 0.98× | ✅ |
| mysql | 50,582 | 51,613 | 0.9800× | 0.97× | ✅ |
| http-client | 34,437 | 37,477 | 0.9189× | 0.93× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,791 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,968 | 0.9276× | 0.96× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.5× | ✅ |
| udp | 7,503 | 8,163 | 0.9192× | 0.95× | ✅ |
| connect | 18,294 | 20,399 | 0.8968× | 0.89714× | ✅ |
| https | 106,561 | 109,080 | 0.9769× | 0.98× | ✅ |
| wss | 101,917 | 105,050 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,698 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,775 | 16,793 | 0.9394× | 0.94295× | ✅ |
| http2-concurrent | 359,058 | 426,575 | 0.8417× | 0.85× | ✅ |
| websocket-64k | 84,752 | 159,959 | 0.5298× | 0.54× | ✅ |
| websocket-fragmented | 10,849 | 16,771 | 0.6469× | 0.67× | ✅ |
| upload | 416,850 | 1,260,390 | 0.3307× | 0.34× | ✅ |
| static | 33,546 | 64,718 | 0.5183× | 0.52× | ✅ |
| client | 18,760 | 20,190 | 0.9292× | 0.93× | ✅ |
| socket | 19,961 | 21,503 | 0.9283× | 0.93× | ✅ |
| pgsql | 23,111 | 26,652 | 0.8671× | 0.88× | ✅ |
| sqlite | 23,513 | 25,857 | 0.9093× | 0.92× | ✅ |
| curl | 83,629 | 87,712 | 0.9534× | 0.96× | ✅ |
| dns | 229,206 | 233,756 | 0.9805× | 0.99× | ✅ |
| file | 103,606 | 129,517 | 0.7999× | 0.79× | ✅ |

Geometric mean 0.8325×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
