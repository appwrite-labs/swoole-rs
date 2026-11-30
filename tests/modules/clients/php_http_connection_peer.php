<?php
$mode=$argv[1];function check(bool $ok,string $message):void{if(!$ok)throw new RuntimeException($message);}
$server=stream_socket_server('tcp://127.0.0.1:0',$errno,$error);check(is_resource($server),'listen');$address=stream_socket_get_name($server,false);
if($mode==='refused'){fclose($server);echo $address,"\n";flush();echo json_encode(['accepts'=>0],JSON_THROW_ON_ERROR),"\n";exit;}
echo $address,"\n";flush();
if($mode==='upgrade-tail'){
 $connection=stream_socket_accept($server,15);check(is_resource($connection),'accept');stream_set_timeout($connection,15);check(str_starts_with((string)fgets($connection),'GET /'),'upgrade request');$key=null;
 while(($header=fgets($connection))!=="\r\n"){check(is_string($header),'upgrade headers');if(str_starts_with(strtolower($header),'sec-websocket-key:'))$key=trim(substr($header,18));}
 check(is_string($key),'WebSocket key');$accept=base64_encode(sha1($key.'258EAFA5-E914-47DA-95CA-C5AB0DC85B11',true));
 $response="HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ".$accept."\r\n\r\n"."\x81\x01Z";
 check(fwrite($connection,$response)===strlen($response),'handshake and frame');check(fread($connection,1)===''&&feof($connection),'client EOF');fclose($connection);fclose($server);echo json_encode(['accepts'=>1,'eof'=>true],JSON_THROW_ON_ERROR),"\n";exit;
}
if($mode==='fragmented'){
 $connection=stream_socket_accept($server,15);check(is_resource($connection),'accept');stream_set_timeout($connection,15);
 foreach([str_repeat('x',131072),'B'] as $body){
  check(str_starts_with((string)fgets($connection),'GET /'),'GET request');do{$header=fgets($connection);check(is_string($header),'headers');}while($header!=="\r\n");
  $head="HTTP/1.1 200 OK\r\nContent-Length: ".strlen($body)."\r\nConnection: keep-alive\r\nX-Split: ";
  check(fwrite($connection,$head)===strlen($head),'partial headers');usleep(20000);
  $remaining="yes\r\n\r\n".$body;while($remaining!==''){$sent=fwrite($connection,$remaining);check($sent!==false&&$sent>0,'response');$remaining=substr($remaining,$sent);}
 }
 check(fread($connection,1)===''&&feof($connection),'client EOF');fclose($connection);fclose($server);echo json_encode(['accepts'=>1,'eof'=>true],JSON_THROW_ON_ERROR),"\n";exit;
}
$count=$mode==='reconnect'?2:1;
for($i=0;$i<$count;++$i){$connection=stream_socket_accept($server,15);check(is_resource($connection),'accept');stream_set_timeout($connection,15);$line=fgets($connection);check(is_string($line)&&str_starts_with($line,'GET /'),'GET request');do{$header=fgets($connection);check(is_string($header),'headers');}while($header!=="\r\n");
 $body=$i===0?'A':'B';$response="HTTP/1.1 200 OK\r\nContent-Length: 1\r\nConnection: keep-alive\r\n\r\n".$body;// A deferred request is closed unanswered: a response its client never reads would turn the FIN into a reset.
 if($mode!=='defer')check(fwrite($connection,$response)===strlen($response),'response');
 if($mode==='reconnect'&&$i===0){fclose($connection);echo "first-closed\n";flush();continue;}
 check(fread($connection,1)===''&&feof($connection),'client EOF');fclose($connection);
}
fclose($server);echo json_encode(['accepts'=>$count,'eof'=>true],JSON_THROW_ON_ERROR),"\n";
