# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `df3c19d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,723 | 15,747 | 0.8715× | 0.89× | ✅ |
| echo-1k | 16,820 | 18,701 | 0.8994× | 0.91× | ✅ |
| json | 21,980 | 23,618 | 0.9306× | 0.95× | ✅ |
| service-health | 16,344 | 18,372 | 0.8896× | 0.91× | ✅ |
| websocket | 6,801 | 8,489 | 0.8011× | 0.82× | ✅ |
| timer | 184,159 | 274,585 | 0.6707× | 0.75× | ✅ |
| app | 128,568 | 139,533 | 0.9214× | 0.92× | ✅ |
| http2 | 19,075 | 21,461 | 0.8888× | 0.9× | ✅ |
| table | 221,004 | 245,931 | 0.8986× | 0.91× | ✅ |
| channel | 92,176 | 101,709 | 0.9063× | 0.9× | ✅ |
| task | 32,999 | 33,347 | 0.9896× | 0.98× | ✅ |
| mysql | 50,578 | 51,613 | 0.9799× | 0.97× | ✅ |
| http-client | 34,441 | 37,477 | 0.9190× | 0.93× | ✅ |
| gzip | 194,372 | 197,583 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,795 | 181,507 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.96× | ✅ |
| tcp-eof | 4,981 | 10,397 | 0.4791× | 0.5× | ✅ |
| udp | 7,504 | 8,164 | 0.9192× | 0.95× | ✅ |
| connect | 18,290 | 20,399 | 0.8966× | 0.89714× | ✅ |
| https | 106,566 | 109,072 | 0.9770× | 0.98× | ✅ |
| wss | 101,920 | 105,049 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,698 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,780 | 16,802 | 0.9391× | 0.94295× | ✅ |
| http2-concurrent | 358,959 | 426,768 | 0.8411× | 0.85× | ✅ |
| websocket-64k | 84,751 | 159,963 | 0.5298× | 0.54× | ✅ |
| websocket-fragmented | 10,853 | 16,774 | 0.6470× | 0.67× | ✅ |
| upload | 416,865 | 1,260,398 | 0.3307× | 0.34× | ✅ |
| static | 33,470 | 64,613 | 0.5180× | 0.52× | ✅ |
| client | 18,755 | 20,189 | 0.9290× | 0.93× | ✅ |
| socket | 19,960 | 21,503 | 0.9283× | 0.93× | ✅ |
| pgsql | 23,096 | 26,652 | 0.8666× | 0.88× | ✅ |
| sqlite | 23,513 | 25,857 | 0.9093× | 0.92× | ✅ |
| curl | 83,593 | 87,710 | 0.9531× | 0.96× | ✅ |
| dns | 229,767 | 234,189 | 0.9811× | 0.99× | ✅ |
| file | 103,588 | 129,516 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8324×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
