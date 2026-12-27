# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `df3c19d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,723 | 15,747 | 0.8714× | 0.89× | ✅ |
| echo-1k | 16,820 | 18,697 | 0.8996× | 0.91× | ✅ |
| json | 21,980 | 23,618 | 0.9306× | 0.95× | ✅ |
| service-health | 16,348 | 18,369 | 0.8900× | 0.91× | ✅ |
| websocket | 6,800 | 8,490 | 0.8009× | 0.82× | ✅ |
| timer | 184,183 | 274,538 | 0.6709× | 0.75× | ✅ |
| app | 128,542 | 139,539 | 0.9212× | 0.92× | ✅ |
| http2 | 19,078 | 21,457 | 0.8891× | 0.9× | ✅ |
| table | 221,004 | 245,931 | 0.8986× | 0.91× | ✅ |
| channel | 92,176 | 101,709 | 0.9063× | 0.9× | ✅ |
| task | 32,999 | 33,355 | 0.9893× | 0.98× | ✅ |
| mysql | 50,581 | 51,598 | 0.9803× | 0.97× | ✅ |
| http-client | 34,442 | 37,455 | 0.9195× | 0.93× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,791 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,968 | 0.9276× | 0.96× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.5× | ✅ |
| udp | 7,503 | 8,163 | 0.9191× | 0.95× | ✅ |
| connect | 18,290 | 20,399 | 0.8966× | 0.89714× | ✅ |
| https | 106,566 | 109,080 | 0.9770× | 0.98× | ✅ |
| wss | 101,920 | 105,050 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,695 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,779 | 16,793 | 0.9396× | 0.94295× | ✅ |
| http2-concurrent | 358,934 | 426,576 | 0.8414× | 0.85× | ✅ |
| websocket-64k | 84,751 | 159,963 | 0.5298× | 0.54× | ✅ |
| websocket-fragmented | 10,853 | 16,771 | 0.6471× | 0.67× | ✅ |
| upload | 416,851 | 1,260,386 | 0.3307× | 0.34× | ✅ |
| static | 33,546 | 64,689 | 0.5186× | 0.52× | ✅ |
| client | 18,760 | 20,190 | 0.9292× | 0.93× | ✅ |
| socket | 19,959 | 21,499 | 0.9284× | 0.93× | ✅ |
| pgsql | 23,109 | 26,625 | 0.8680× | 0.88× | ✅ |
| sqlite | 23,513 | 25,857 | 0.9093× | 0.92× | ✅ |
| curl | 83,673 | 87,784 | 0.9532× | 0.96× | ✅ |
| dns | 229,631 | 234,160 | 0.9807× | 0.99× | ✅ |
| file | 103,589 | 129,519 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8325×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
