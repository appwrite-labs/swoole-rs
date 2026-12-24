# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `df3c19d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,751 | 0.8713× | 0.89× | ✅ |
| echo-1k | 16,815 | 18,701 | 0.8992× | 0.91× | ✅ |
| json | 21,976 | 23,609 | 0.9308× | 0.95× | ✅ |
| service-health | 16,344 | 18,372 | 0.8896× | 0.91× | ✅ |
| websocket | 6,801 | 8,489 | 0.8011× | 0.82× | ✅ |
| timer | 184,135 | 274,513 | 0.6708× | 0.75× | ✅ |
| app | 128,597 | 139,566 | 0.9214× | 0.92× | ✅ |
| http2 | 19,074 | 21,461 | 0.8888× | 0.9× | ✅ |
| table | 221,516 | 245,931 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,709 | 0.9063× | 0.9× | ✅ |
| task | 32,998 | 33,351 | 0.9894× | 0.98× | ✅ |
| mysql | 50,562 | 51,617 | 0.9796× | 0.97× | ✅ |
| http-client | 34,439 | 37,473 | 0.9190× | 0.93× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,795 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9278× | 0.96× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.5× | ✅ |
| udp | 7,504 | 8,163 | 0.9192× | 0.95× | ✅ |
| connect | 18,294 | 20,399 | 0.8968× | 0.89714× | ✅ |
| https | 106,566 | 109,075 | 0.9770× | 0.98× | ✅ |
| wss | 101,914 | 105,049 | 0.9701× | 0.97× | ✅ |
| atomic | 50,849 | 51,698 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,775 | 16,799 | 0.9391× | 0.94295× | ✅ |
| http2-concurrent | 359,151 | 426,767 | 0.8416× | 0.85× | ✅ |
| websocket-64k | 84,752 | 159,963 | 0.5298× | 0.54× | ✅ |
| websocket-fragmented | 10,854 | 16,771 | 0.6472× | 0.67× | ✅ |
| upload | 416,851 | 1,260,395 | 0.3307× | 0.34× | ✅ |
| static | 33,463 | 64,606 | 0.5180× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,955 | 21,503 | 0.9280× | 0.93× | ✅ |
| pgsql | 23,110 | 26,631 | 0.8678× | 0.88× | ✅ |
| sqlite | 23,513 | 25,848 | 0.9097× | 0.92× | ✅ |
| curl | 83,615 | 87,476 | 0.9559× | 0.96× | ✅ |
| dns | 229,356 | 234,237 | 0.9792× | 0.99× | ✅ |
| file | 103,582 | 129,507 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8325×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
