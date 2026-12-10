# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `5080d66` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,905 | 15,792 | 0.8805× | 0.89× | ✅ |
| echo-1k | 16,966 | 18,757 | 0.9045× | 0.91× | ✅ |
| json | 22,148 | 23,633 | 0.9371× | 0.95× | ✅ |
| service-health | 16,506 | 18,355 | 0.8993× | 0.91× | ✅ |
| websocket | 7,001 | 8,506 | 0.8231× | 0.82× | ✅ |
| timer | 205,948 | 327,542 | 0.6288× | 0.63× | ✅ |
| app | 130,106 | 141,567 | 0.9190× | 0.92× | ✅ |
| http2 | 19,999 | 21,351 | 0.9367× | 0.92× | ✅ |
| table | 222,452 | 247,212 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,618 | 0.9059× | 0.9× | ✅ |
| task | 32,932 | 33,520 | 0.9824× | 0.98× | ✅ |
| mysql | 50,720 | 52,291 | 0.9700× | 0.97× | ✅ |
| http-client | 35,510 | 37,713 | 0.9416× | 0.93× | ✅ |
| gzip | 194,683 | 197,661 | 0.9849× | 0.99× | ✅ |
| websocket-deflate | 180,159 | 181,773 | 0.9911× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,388 | 0.4975× | 0.5× | ✅ |
| udp | 7,725 | 8,136 | 0.9495× | 0.95× | ✅ |
| connect | 18,576 | 20,528 | 0.9049× | 0.89× | ✅ |
| https | 106,751 | 109,319 | 0.9765× | 0.98× | ✅ |
| wss | 102,117 | 105,230 | 0.9704× | 0.97× | ✅ |
| atomic | 51,017 | 51,703 | 0.9867× | 0.98× | ✅ |
| process-mode | 15,902 | 17,789 | 0.8939× | 0.89× | ✅ |
| http2-concurrent | 359,873 | 419,442 | 0.8580× | 0.85× | ✅ |
| websocket-64k | 84,928 | 159,950 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,338 | 17,337 | 0.6540× | 0.65× | ✅ |
| upload | 417,444 | 1,260,593 | 0.3311× | 0.34× | ✅ |
| static | 33,233 | 64,753 | 0.5132× | 0.52× | ✅ |
| client | 18,908 | 20,465 | 0.9239× | 0.93× | ✅ |
| socket | 20,112 | 21,785 | 0.9232× | 0.93× | ✅ |
| pgsql | 23,178 | 25,405 | 0.9123× | 0.92× | ✅ |
| sqlite | 23,746 | 25,916 | 0.9163× | 0.92× | ✅ |
| curl | 84,313 | 87,875 | 0.9595× | 0.96× | ✅ |
| dns | 231,157 | 234,446 | 0.9860× | 0.99× | ✅ |
| file | 104,189 | 134,337 | 0.7756× | 0.79× | ✅ |

Geometric mean 0.8369×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
