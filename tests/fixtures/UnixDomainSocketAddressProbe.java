import java.net.SocketAddress;
import java.net.UnixDomainSocketAddress;
import java.nio.file.InvalidPathException;
import java.nio.file.Path;

public class UnixDomainSocketAddressProbe {
    public static void main(String[] args) {
        Path path = Path.of("run//app.sock");
        UnixDomainSocketAddress endpoint = UnixDomainSocketAddress.of(path);
        SocketAddress other = UnixDomainSocketAddress.of("run/app.sock");
        System.out.println(endpoint);
        System.out.println(endpoint.getPath() == path);
        System.out.println(endpoint.equals(other) + ":" + other.equals(endpoint));
        System.out.println(endpoint.hashCode() == path.hashCode());
        System.out.println(endpoint.equals(path) + ":" + endpoint.equals(null));
        System.out.println(endpoint.equals(UnixDomainSocketAddress.of("run/./app.sock")));
        System.out.println("unnamed=[" + UnixDomainSocketAddress.of("") + "]");
        try { UnixDomainSocketAddress.of((String) null); }
        catch (NullPointerException e) { System.out.println("missing name"); }
        try { UnixDomainSocketAddress.of((Path) null); }
        catch (NullPointerException e) { System.out.println("missing path"); }
        try { UnixDomainSocketAddress.of("a\0b"); }
        catch (InvalidPathException e) { System.out.println("invalid path"); }
    }
}
