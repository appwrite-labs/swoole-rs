# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `302893e` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,038 | 15,796 | 0.8887× | 0.89× | ✅ |
| echo-1k | 17,094 | 18,757 | 0.9113× | 0.91× | ✅ |
| json | 22,282 | 23,633 | 0.9428× | 0.95× | ✅ |
| service-health | 16,640 | 18,355 | 0.9066× | 0.91× | ✅ |
| websocket | 7,001 | 8,509 | 0.8228× | 0.82× | ✅ |
| timer | 206,090 | 327,529 | 0.6292× | 0.63× | ✅ |
| app | 130,472 | 141,513 | 0.9220× | 0.92× | ✅ |
| http2 | 19,971 | 21,354 | 0.9352× | 0.92× | ✅ |
| table | 222,584 | 247,216 | 0.9004× | 0.91× | ✅ |
| channel | 92,190 | 101,622 | 0.9072× | 0.9× | ✅ |
| task | 33,063 | 33,519 | 0.9864× | 0.98× | ✅ |
| mysql | 50,849 | 52,291 | 0.9724× | 0.97× | ✅ |
| http-client | 35,588 | 37,712 | 0.9437× | 0.93× | ✅ |
| gzip | 194,507 | 197,661 | 0.9840× | 0.99× | ✅ |
| websocket-deflate | 180,159 | 181,773 | 0.9911× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,946 | 0.9718× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,385 | 0.4977× | 0.5× | ✅ |
| udp | 7,725 | 8,136 | 0.9495× | 0.95× | ✅ |
| connect | 18,597 | 20,593 | 0.9031× | 0.89× | ✅ |
| https | 106,880 | 109,373 | 0.9772× | 0.98× | ✅ |
| wss | 102,112 | 105,253 | 0.9702× | 0.97× | ✅ |
| atomic | 51,150 | 51,703 | 0.9893× | 0.98× | ✅ |
| process-mode | 16,038 | 17,815 | 0.9002× | 0.89× | ✅ |
| http2-concurrent | 359,249 | 422,102 | 0.8511× | 0.85× | ✅ |
| websocket-64k | 84,932 | 160,011 | 0.5308× | 0.54× | ✅ |
| websocket-fragmented | 11,336 | 17,419 | 0.6508× | 0.65× | ✅ |
| upload | 417,563 | 1,260,678 | 0.3312× | 0.34× | ✅ |
| static | 33,360 | 64,894 | 0.5141× | 0.52× | ✅ |
| client | 19,043 | 20,464 | 0.9306× | 0.93× | ✅ |
| socket | 20,245 | 21,786 | 0.9293× | 0.93× | ✅ |
| pgsql | 23,323 | 25,409 | 0.9179× | 0.92× | ✅ |
| sqlite | 23,889 | 25,916 | 0.9218× | 0.92× | ✅ |
| curl | 84,425 | 88,054 | 0.9588× | 0.96× | ✅ |
| dns | 231,099 | 234,651 | 0.9849× | 0.99× | ✅ |
| file | 104,315 | 134,266 | 0.7769× | 0.79× | ✅ |

Geometric mean 0.8384×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
