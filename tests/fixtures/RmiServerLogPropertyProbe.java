import java.io.PrintStream;
import java.rmi.server.RemoteServer;

public class RmiServerLogPropertyProbe {
    public static void main(String[] args) {
        System.setProperty("java.rmi.server.logCalls", "true");
        PrintStream out = RemoteServer.getLog();
        System.out.println(out != null);
        System.clearProperty("java.rmi.server.logCalls");
        System.out.println(RemoteServer.getLog() == out);
        RemoteServer.setLog(null);
        System.out.println(RemoteServer.getLog() == null);
    }
}
