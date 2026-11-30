# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `bd751c1` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,715 | 15,213 | 0.9015× | 0.91× | ✅ |
| echo-1k | 16,758 | 18,165 | 0.9225× | 0.92× | ✅ |
| json | 22,050 | 23,173 | 0.9515× | 0.95× | ✅ |
| service-health | 16,308 | 17,782 | 0.9171× | 0.92× | ✅ |
| websocket | 6,740 | 8,192 | 0.8227× | 0.81× | ✅ |
| timer | 202,217 | 313,869 | 0.6443× | 0.65× | ✅ |
| app | 127,541 | 135,951 | 0.9381× | 0.93× | ✅ |
| http2 | 19,177 | 20,499 | 0.9355× | 0.92× | ✅ |
| table | 194,793 | 201,885 | 0.9649× | 0.96× | ✅ |
| channel | 137,019 | 154,687 | 0.8858× | 0.88× | ✅ |
| task | 32,076 | 33,265 | 0.9643× | 0.96× | ✅ |
| mysql | 50,290 | 51,085 | 0.9844× | 0.97× | ✅ |
| http-client | 33,653 | 35,793 | 0.9402× | 0.93× | ✅ |
| gzip | 194,290 | 197,095 | 0.9858× | 0.99× | ✅ |
| websocket-deflate | 180,025 | 181,565 | 0.9915× | 0.99× | ✅ |
| tcp-length | 4,662 | 4,763 | 0.9788× | 0.96× | ✅ |
| tcp-eof | 5,067 | 10,228 | 0.4954× | 0.5× | ✅ |
| udp | 7,616 | 7,987 | 0.9536× | 0.95× | ✅ |
| connect | 17,494 | 18,734 | 0.9338× | 0.93× | ✅ |
| https | 106,288 | 108,806 | 0.9769× | 0.98× | ✅ |
| wss | 101,572 | 104,789 | 0.9693× | 0.97× | ✅ |
| atomic | 50,423 | 51,276 | 0.9834× | 0.97× | ✅ |
| process-mode | 15,407 | 17,027 | 0.9048× | 0.89× | ✅ |
| http2-concurrent | 366,717 | 408,893 | 0.8969× | 0.89× | ✅ |
| websocket-64k | 90,038 | 159,683 | 0.5639× | 0.57× | ✅ |
| websocket-fragmented | 11,963 | 16,364 | 0.7311× | 0.72× | ✅ |
| upload | 418,891 | 1,322,429 | 0.3168× | 0.32× | ✅ |
| static | 25,428 | 41,063 | 0.6192× | 0.62× | ✅ |
| client | 18,598 | 19,721 | 0.9431× | 0.93× | ✅ |
| socket | 19,835 | 21,026 | 0.9434× | 0.93× | ✅ |
| pgsql | 22,889 | 24,663 | 0.9281× | 0.92× | ✅ |
| sqlite | 23,474 | 25,268 | 0.9290× | 0.93× | ✅ |
| curl | 86,080 | 90,546 | 0.9507× | 0.95× | ✅ |
| dns | 230,025 | 232,906 | 0.9876× | 0.99× | ✅ |
| file | 108,735 | 131,065 | 0.8296× | 0.83× | ✅ |

Geometric mean 0.8539×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
