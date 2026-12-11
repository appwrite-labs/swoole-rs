# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `26f8a18` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,900 | 15,796 | 0.8800× | 0.89× | ✅ |
| echo-1k | 16,961 | 18,757 | 0.9042× | 0.91× | ✅ |
| json | 22,149 | 23,633 | 0.9372× | 0.95× | ✅ |
| service-health | 16,504 | 18,355 | 0.8992× | 0.91× | ✅ |
| websocket | 7,001 | 8,502 | 0.8235× | 0.82× | ✅ |
| timer | 205,955 | 327,480 | 0.6289× | 0.63× | ✅ |
| app | 130,117 | 141,535 | 0.9193× | 0.92× | ✅ |
| http2 | 19,993 | 21,351 | 0.9364× | 0.92× | ✅ |
| table | 222,452 | 247,216 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,618 | 0.9059× | 0.9× | ✅ |
| task | 32,927 | 33,524 | 0.9822× | 0.98× | ✅ |
| mysql | 50,720 | 52,291 | 0.9700× | 0.97× | ✅ |
| http-client | 35,508 | 37,712 | 0.9416× | 0.93× | ✅ |
| gzip | 194,687 | 197,661 | 0.9850× | 0.99× | ✅ |
| websocket-deflate | 180,159 | 181,773 | 0.9911× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,388 | 0.4975× | 0.5× | ✅ |
| udp | 7,730 | 8,137 | 0.9501× | 0.95× | ✅ |
| connect | 18,600 | 20,528 | 0.9061× | 0.89× | ✅ |
| https | 106,751 | 109,310 | 0.9766× | 0.98× | ✅ |
| wss | 102,117 | 105,221 | 0.9705× | 0.97× | ✅ |
| atomic | 51,017 | 51,703 | 0.9867× | 0.98× | ✅ |
| process-mode | 15,904 | 17,789 | 0.8940× | 0.89× | ✅ |
| http2-concurrent | 359,956 | 419,443 | 0.8582× | 0.85× | ✅ |
| websocket-64k | 84,932 | 159,946 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,336 | 17,340 | 0.6537× | 0.65× | ✅ |
| upload | 417,435 | 1,260,596 | 0.3311× | 0.34× | ✅ |
| static | 33,337 | 64,829 | 0.5142× | 0.52× | ✅ |
| client | 18,908 | 20,464 | 0.9239× | 0.93× | ✅ |
| socket | 20,112 | 21,785 | 0.9232× | 0.93× | ✅ |
| pgsql | 23,182 | 25,409 | 0.9124× | 0.92× | ✅ |
| sqlite | 23,744 | 25,912 | 0.9163× | 0.92× | ✅ |
| curl | 83,890 | 88,054 | 0.9527× | 0.96× | ✅ |
| dns | 231,286 | 234,299 | 0.9871× | 0.99× | ✅ |
| file | 104,166 | 134,338 | 0.7754× | 0.79× | ✅ |

Geometric mean 0.8368×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
