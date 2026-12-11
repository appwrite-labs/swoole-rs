<?php
function check(bool $ok,string $message):void {if(!$ok)throw new RuntimeException($message);}
function acceptPeer($server) {
    $connection=stream_socket_accept($server,15);
    check(is_resource($connection),'accept');
    stream_set_timeout($connection,15);
    return $connection;
}
function exchange($connection,string $word):void {
    check(fgets($connection)===$word."\n",'request order:'.$word);
    check(fwrite($connection,strtoupper($word)."\n")===strlen($word)+1,'response');
}
function expectClose($connection,string $owner):void {
    check(fread($connection,1)===''&&feof($connection),$owner.' EOF');
    fclose($connection);
}
$server=stream_socket_server('tcp://127.0.0.1:0',$errno,$error);check(is_resource($server),'listen');echo stream_socket_get_name($server,false),"\n";flush();
$parent=acceptPeer($server);
exchange($parent,'one');
// Swoole 6.3.1 retires inherited idle connections in the child at fork.
$child=acceptPeer($server);
exchange($child,'child');
expectClose($child,'child');
exchange($parent,'parent');
expectClose($parent,'parent');
fclose($server);
echo json_encode(['accepts'=>2,'requests'=>3,'eof'=>true],JSON_THROW_ON_ERROR),"\n";
