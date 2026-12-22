import java.net.URL;
import java.net.URLConnection;

public class BootHeaderProbe {
    public static void main(String[] args) throws Exception {
        for (String name : new String[]{"app.txt", "dependency.txt"}) {
            URL member = BootHeaderProbe.class.getClassLoader().getResource(name);
            if (member == null) throw new AssertionError(name);
            System.out.println(name);
            for (URL url : new URL[]{member, new URL(member, "/"), new URL(member, "missing.txt")}) {
                URLConnection c = url.openConnection();
                System.out.println(c.getHeaderField("content-type") + " " + c.getHeaderField("content-length") + " " + c.getHeaderField("last-modified"));
                System.out.println(c.getHeaderField("Content-Type") + " "
                        + c.getHeaderField("Content-Length") + " "
                        + c.getHeaderField("Last-Modified"));
                System.out.println(c.getLastModified() + " " + c.getHeaderFieldDate("last-modified", -1)
                        + " " + c.getContentLengthLong() + " " + c.getContentType());
            }
        }
    }
}
