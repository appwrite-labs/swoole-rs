# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `98892a6` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,900 | 15,796 | 0.8800× | 0.89× | ✅ |
| echo-1k | 16,966 | 18,757 | 0.9045× | 0.91× | ✅ |
| json | 22,149 | 23,634 | 0.9372× | 0.95× | ✅ |
| service-health | 16,504 | 18,355 | 0.8992× | 0.91× | ✅ |
| websocket | 7,001 | 8,502 | 0.8235× | 0.82× | ✅ |
| timer | 205,925 | 327,485 | 0.6288× | 0.63× | ✅ |
| app | 130,086 | 141,460 | 0.9196× | 0.92× | ✅ |
| http2 | 19,996 | 21,350 | 0.9365× | 0.92× | ✅ |
| table | 222,452 | 247,212 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,618 | 0.9059× | 0.9× | ✅ |
| task | 32,931 | 33,520 | 0.9824× | 0.98× | ✅ |
| mysql | 50,716 | 52,285 | 0.9700× | 0.97× | ✅ |
| http-client | 35,517 | 37,715 | 0.9417× | 0.93× | ✅ |
| gzip | 194,746 | 197,661 | 0.9853× | 0.99× | ✅ |
| websocket-deflate | 180,159 | 181,773 | 0.9911× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,388 | 0.4975× | 0.5× | ✅ |
| udp | 7,725 | 8,136 | 0.9495× | 0.95× | ✅ |
| connect | 18,572 | 20,528 | 0.9047× | 0.89× | ✅ |
| https | 106,751 | 109,319 | 0.9765× | 0.98× | ✅ |
| wss | 102,117 | 105,230 | 0.9704× | 0.97× | ✅ |
| atomic | 51,017 | 51,703 | 0.9867× | 0.98× | ✅ |
| process-mode | 15,901 | 17,796 | 0.8935× | 0.89× | ✅ |
| http2-concurrent | 359,860 | 419,450 | 0.8579× | 0.85× | ✅ |
| websocket-64k | 84,932 | 159,946 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,338 | 17,337 | 0.6540× | 0.65× | ✅ |
| upload | 417,445 | 1,260,593 | 0.3311× | 0.34× | ✅ |
| static | 33,251 | 64,771 | 0.5134× | 0.52× | ✅ |
| client | 18,915 | 20,468 | 0.9241× | 0.93× | ✅ |
| socket | 20,112 | 21,785 | 0.9232× | 0.93× | ✅ |
| pgsql | 23,190 | 25,408 | 0.9127× | 0.92× | ✅ |
| sqlite | 23,746 | 25,901 | 0.9168× | 0.92× | ✅ |
| curl | 84,312 | 87,979 | 0.9583× | 0.96× | ✅ |
| dns | 231,086 | 234,410 | 0.9858× | 0.99× | ✅ |
| file | 104,155 | 134,341 | 0.7753× | 0.79× | ✅ |

Geometric mean 0.8369×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
