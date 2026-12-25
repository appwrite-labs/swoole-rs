# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `df3c19d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,747 | 0.8715× | 0.89× | ✅ |
| echo-1k | 16,820 | 18,701 | 0.8994× | 0.91× | ✅ |
| json | 21,980 | 23,618 | 0.9306× | 0.95× | ✅ |
| service-health | 16,344 | 18,372 | 0.8896× | 0.91× | ✅ |
| websocket | 6,801 | 8,487 | 0.8013× | 0.82× | ✅ |
| timer | 184,124 | 274,649 | 0.6704× | 0.75× | ✅ |
| app | 128,577 | 139,461 | 0.9220× | 0.92× | ✅ |
| http2 | 19,076 | 21,460 | 0.8889× | 0.9× | ✅ |
| table | 221,008 | 245,931 | 0.8987× | 0.91× | ✅ |
| channel | 92,176 | 101,709 | 0.9063× | 0.9× | ✅ |
| task | 32,999 | 33,347 | 0.9896× | 0.98× | ✅ |
| mysql | 50,582 | 51,613 | 0.9800× | 0.97× | ✅ |
| http-client | 34,433 | 37,476 | 0.9188× | 0.93× | ✅ |
| gzip | 194,372 | 197,583 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,795 | 181,507 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9277× | 0.96× | ✅ |
| tcp-eof | 4,981 | 10,397 | 0.4791× | 0.5× | ✅ |
| udp | 7,503 | 8,163 | 0.9192× | 0.95× | ✅ |
| connect | 18,294 | 20,395 | 0.8970× | 0.89714× | ✅ |
| https | 106,570 | 109,072 | 0.9771× | 0.98× | ✅ |
| wss | 101,920 | 105,046 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,698 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,775 | 16,806 | 0.9386× | 0.94295× | ✅ |
| http2-concurrent | 359,011 | 426,768 | 0.8412× | 0.85× | ✅ |
| websocket-64k | 84,752 | 159,963 | 0.5298× | 0.54× | ✅ |
| websocket-fragmented | 10,853 | 16,774 | 0.6470× | 0.67× | ✅ |
| upload | 416,850 | 1,260,396 | 0.3307× | 0.34× | ✅ |
| static | 33,463 | 64,606 | 0.5180× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,955 | 21,502 | 0.9281× | 0.93× | ✅ |
| pgsql | 23,110 | 26,651 | 0.8671× | 0.88× | ✅ |
| sqlite | 23,513 | 25,857 | 0.9093× | 0.92× | ✅ |
| curl | 83,488 | 87,646 | 0.9526× | 0.96× | ✅ |
| dns | 229,182 | 234,374 | 0.9778× | 0.99× | ✅ |
| file | 103,589 | 129,519 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8323×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
