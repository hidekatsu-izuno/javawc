import java.io.IOException;
import java.net.HttpRetryException;
import java.net.JarURLConnection;
import java.net.URL;
import java.net.URLConnection;
import java.util.jar.JarEntry;
import java.util.jar.JarFile;

public final class JarConnectionFieldsProbe extends JarURLConnection {
    private JarEntry entry;

    private JarConnectionFieldsProbe(URL url) throws IOException { super(url); }
    public void connect() { connected = true; }
    public JarFile getJarFile() { throw new AssertionError("entry override ignored"); }
    public JarEntry getJarEntry() { return entry; }

    public static void main(String[] args) throws Exception {
        URL resource = JarConnectionFieldsProbe.class.getResource("JarConnectionFieldsProbe.class");
        JarURLConnection archive = (JarURLConnection) resource.openConnection();
        System.out.println(archive.getEntryName());
        System.out.println(archive.getCertificates() == null);
        JarConnectionFieldsProbe custom = new JarConnectionFieldsProbe(resource);
        System.out.println(custom.jarFileURLConnection == null);
        custom.jarFileURLConnection = archive;
        URLConnection delegate = custom.jarFileURLConnection;
        System.out.println(delegate == archive);
        System.out.println(custom.getCertificates() == null);
        custom.entry = new JarEntry("unsigned");
        System.out.println(custom.getCertificates() == null);
        HttpRetryException retry = new HttpRetryException("moved", 307, "/new");
        System.out.println(retry.responseCode() + "/" + retry.getReason() + "/" + retry.getLocation());
    }
}
