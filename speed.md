# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `245cf64` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,035 | 15,792 | 0.8887× | 0.89× | ✅ |
| echo-1k | 17,087 | 18,758 | 0.9109× | 0.91× | ✅ |
| json | 22,279 | 23,633 | 0.9427× | 0.95× | ✅ |
| service-health | 16,637 | 18,355 | 0.9064× | 0.91× | ✅ |
| websocket | 7,017 | 8,509 | 0.8247× | 0.82× | ✅ |
| timer | 205,981 | 327,478 | 0.6290× | 0.63× | ✅ |
| app | 130,419 | 141,570 | 0.9212× | 0.92× | ✅ |
| http2 | 19,946 | 21,351 | 0.9342× | 0.92× | ✅ |
| table | 222,581 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,222 | 101,618 | 0.9075× | 0.9× | ✅ |
| task | 33,086 | 33,521 | 0.9870× | 0.98× | ✅ |
| mysql | 50,848 | 52,295 | 0.9723× | 0.97× | ✅ |
| http-client | 35,597 | 37,706 | 0.9441× | 0.93× | ✅ |
| gzip | 194,602 | 197,661 | 0.9845× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,745 | 8,137 | 0.9519× | 0.95× | ✅ |
| connect | 18,594 | 20,593 | 0.9029× | 0.89× | ✅ |
| https | 106,887 | 109,369 | 0.9773× | 0.98× | ✅ |
| wss | 102,133 | 105,253 | 0.9704× | 0.97× | ✅ |
| atomic | 51,143 | 51,703 | 0.9892× | 0.98× | ✅ |
| process-mode | 16,050 | 17,831 | 0.9001× | 0.89× | ✅ |
| http2-concurrent | 360,988 | 422,100 | 0.8552× | 0.85× | ✅ |
| websocket-64k | 84,964 | 160,007 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,407 | 17,416 | 0.6550× | 0.65× | ✅ |
| upload | 417,559 | 1,260,676 | 0.3312× | 0.34× | ✅ |
| static | 33,335 | 64,854 | 0.5140× | 0.52× | ✅ |
| client | 19,036 | 20,468 | 0.9300× | 0.93× | ✅ |
| socket | 20,248 | 21,786 | 0.9294× | 0.93× | ✅ |
| pgsql | 23,294 | 25,376 | 0.9180× | 0.92× | ✅ |
| sqlite | 23,894 | 25,891 | 0.9229× | 0.92× | ✅ |
| curl | 84,415 | 88,031 | 0.9589× | 0.96× | ✅ |
| dns | 231,186 | 234,659 | 0.9852× | 0.99× | ✅ |
| file | 110,142 | 140,038 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8397×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
