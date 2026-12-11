# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `dce1564` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,900 | 15,745 | 0.8829× | 0.89× | ✅ |
| echo-1k | 16,966 | 18,703 | 0.9071× | 0.91× | ✅ |
| json | 22,149 | 23,579 | 0.9394× | 0.95× | ✅ |
| service-health | 16,504 | 18,355 | 0.8992× | 0.91× | ✅ |
| websocket | 7,006 | 8,479 | 0.8262× | 0.82× | ✅ |
| timer | 205,948 | 327,463 | 0.6289× | 0.63× | ✅ |
| app | 130,105 | 141,431 | 0.9199× | 0.92× | ✅ |
| http2 | 19,992 | 21,350 | 0.9364× | 0.92× | ✅ |
| table | 222,452 | 247,216 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,622 | 0.9059× | 0.9× | ✅ |
| task | 32,932 | 33,517 | 0.9826× | 0.98× | ✅ |
| mysql | 50,720 | 52,291 | 0.9699× | 0.97× | ✅ |
| http-client | 35,511 | 37,708 | 0.9417× | 0.93× | ✅ |
| gzip | 194,698 | 197,661 | 0.9850× | 0.99× | ✅ |
| websocket-deflate | 180,159 | 181,773 | 0.9911× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,388 | 0.4975× | 0.5× | ✅ |
| udp | 7,725 | 8,136 | 0.9496× | 0.95× | ✅ |
| connect | 18,604 | 20,528 | 0.9063× | 0.89× | ✅ |
| https | 106,746 | 109,319 | 0.9765× | 0.98× | ✅ |
| wss | 102,117 | 105,221 | 0.9705× | 0.97× | ✅ |
| atomic | 51,017 | 51,700 | 0.9868× | 0.98× | ✅ |
| process-mode | 15,898 | 17,785 | 0.8939× | 0.89× | ✅ |
| http2-concurrent | 359,877 | 419,449 | 0.8580× | 0.85× | ✅ |
| websocket-64k | 84,927 | 159,946 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,336 | 17,337 | 0.6539× | 0.65× | ✅ |
| upload | 417,428 | 1,260,596 | 0.3311× | 0.34× | ✅ |
| static | 33,330 | 64,822 | 0.5142× | 0.52× | ✅ |
| client | 18,912 | 20,468 | 0.9240× | 0.93× | ✅ |
| socket | 20,112 | 21,785 | 0.9232× | 0.93× | ✅ |
| pgsql | 23,183 | 25,412 | 0.9123× | 0.92× | ✅ |
| sqlite | 23,747 | 25,901 | 0.9168× | 0.92× | ✅ |
| curl | 84,307 | 88,053 | 0.9575× | 0.96× | ✅ |
| dns | 231,563 | 234,571 | 0.9872× | 0.99× | ✅ |
| file | 104,160 | 134,341 | 0.7753× | 0.79× | ✅ |

Geometric mean 0.8373×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
