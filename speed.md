# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `302893e` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,034 | 15,745 | 0.8914× | 0.89× | ✅ |
| echo-1k | 17,098 | 18,706 | 0.9140× | 0.91× | ✅ |
| json | 22,290 | 23,582 | 0.9452× | 0.95× | ✅ |
| service-health | 16,640 | 18,355 | 0.9066× | 0.91× | ✅ |
| websocket | 7,001 | 8,482 | 0.8254× | 0.82× | ✅ |
| timer | 206,125 | 327,405 | 0.6296× | 0.63× | ✅ |
| app | 130,531 | 141,245 | 0.9241× | 0.92× | ✅ |
| http2 | 19,964 | 21,351 | 0.9350× | 0.92× | ✅ |
| table | 222,584 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,190 | 101,618 | 0.9072× | 0.9× | ✅ |
| task | 33,062 | 33,524 | 0.9862× | 0.98× | ✅ |
| mysql | 50,851 | 52,291 | 0.9725× | 0.97× | ✅ |
| http-client | 35,592 | 37,709 | 0.9439× | 0.93× | ✅ |
| gzip | 194,507 | 197,661 | 0.9840× | 0.99× | ✅ |
| websocket-deflate | 180,159 | 181,773 | 0.9911× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,388 | 0.4975× | 0.5× | ✅ |
| udp | 7,725 | 8,136 | 0.9495× | 0.95× | ✅ |
| connect | 18,597 | 20,593 | 0.9031× | 0.89× | ✅ |
| https | 106,880 | 109,369 | 0.9772× | 0.98× | ✅ |
| wss | 102,116 | 105,253 | 0.9702× | 0.97× | ✅ |
| atomic | 51,150 | 51,700 | 0.9894× | 0.98× | ✅ |
| process-mode | 16,038 | 17,835 | 0.8993× | 0.89× | ✅ |
| http2-concurrent | 359,241 | 422,099 | 0.8511× | 0.85× | ✅ |
| websocket-64k | 84,931 | 160,007 | 0.5308× | 0.54× | ✅ |
| websocket-fragmented | 11,336 | 17,419 | 0.6508× | 0.65× | ✅ |
| upload | 417,563 | 1,260,675 | 0.3312× | 0.34× | ✅ |
| static | 33,293 | 64,827 | 0.5136× | 0.52× | ✅ |
| client | 19,040 | 20,468 | 0.9302× | 0.93× | ✅ |
| socket | 20,248 | 21,786 | 0.9294× | 0.93× | ✅ |
| pgsql | 23,317 | 25,409 | 0.9177× | 0.92× | ✅ |
| sqlite | 23,881 | 25,916 | 0.9215× | 0.92× | ✅ |
| curl | 84,471 | 88,063 | 0.9592× | 0.96× | ✅ |
| dns | 231,448 | 234,702 | 0.9861× | 0.99× | ✅ |
| file | 104,329 | 134,341 | 0.7766× | 0.79× | ✅ |

Geometric mean 0.8387×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
