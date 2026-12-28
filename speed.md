# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `4509d85` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,747 | 0.8715× | 0.88× | ✅ |
| echo-1k | 16,820 | 18,697 | 0.8996× | 0.9× | ✅ |
| json | 21,980 | 23,609 | 0.9310× | 0.94× | ✅ |
| service-health | 16,348 | 18,369 | 0.8900× | 0.89× | ✅ |
| websocket | 6,800 | 8,489 | 0.8010× | 0.81× | ✅ |
| timer | 184,165 | 274,508 | 0.6709× | 0.68× | ✅ |
| app | 128,568 | 139,584 | 0.9211× | 0.92× | ✅ |
| http2 | 19,077 | 21,457 | 0.8891× | 0.89× | ✅ |
| table | 221,520 | 245,934 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,999 | 33,347 | 0.9896× | 0.98× | ✅ |
| mysql | 50,582 | 51,613 | 0.9800× | 0.97× | ✅ |
| http-client | 34,441 | 37,477 | 0.9190× | 0.92× | ✅ |
| gzip | 194,372 | 197,584 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,795 | 181,507 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,968 | 0.9276× | 0.93× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.48× | ✅ |
| udp | 7,503 | 8,163 | 0.9191× | 0.92× | ✅ |
| connect | 18,294 | 20,399 | 0.8968× | 0.89714× | ✅ |
| https | 106,566 | 109,080 | 0.9770× | 0.98× | ✅ |
| wss | 101,920 | 105,055 | 0.9702× | 0.97× | ✅ |
| atomic | 50,845 | 51,698 | 0.9835× | 0.98× | ✅ |
| process-mode | 15,778 | 16,805 | 0.9389× | 0.94× | ✅ |
| http2-concurrent | 359,370 | 426,768 | 0.8421× | 0.85× | ✅ |
| websocket-64k | 84,756 | 159,963 | 0.5298× | 0.53× | ✅ |
| websocket-fragmented | 10,849 | 16,774 | 0.6468× | 0.65× | ✅ |
| upload | 416,850 | 1,260,398 | 0.3307× | 0.34× | ✅ |
| static | 33,575 | 64,718 | 0.5188× | 0.52× | ✅ |
| client | 18,763 | 20,189 | 0.9294× | 0.93× | ✅ |
| socket | 19,959 | 21,499 | 0.9284× | 0.93× | ✅ |
| pgsql | 23,111 | 26,627 | 0.8680× | 0.87× | ✅ |
| sqlite | 23,513 | 25,848 | 0.9096× | 0.91× | ✅ |
| curl | 83,508 | 87,736 | 0.9518× | 0.96× | ✅ |
| dns | 229,572 | 233,476 | 0.9833× | 0.99× | ✅ |
| file | 103,588 | 129,510 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8326×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
