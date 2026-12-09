import java.net.URL;
import java.security.CodeSource;
import java.security.ProtectionDomain;
import java.security.cert.Certificate;
import javax.tools.JavaCompiler;
import javax.tools.ToolProvider;

public class ProtectionDomainProbe {
    static class Nested {}

    public static void main(String[] args) throws Exception {
        ProtectionDomain app = ProtectionDomainProbe.class.getProtectionDomain();
        System.out.println(app == ProtectionDomainProbe.class.getProtectionDomain());
        System.out.println(app == Nested.class.getProtectionDomain());
        System.out.println(app.getClassLoader() == ProtectionDomainProbe.class.getClassLoader());
        System.out.println(app.getPrincipals().length);
        CodeSource source = app.getCodeSource();
        URL location = source.getLocation();
        System.out.println(location != null);
        System.out.println(location.equals(source.getLocation()));
        System.out.println(location.toURI().toString().equals(location.toExternalForm()));
        System.out.println(Object.class.getProtectionDomain().getCodeSource() == null);
        System.out.println(int.class.getProtectionDomain().getCodeSource() == null);
        System.out.println(ProtectionDomainProbe[].class.getProtectionDomain().getCodeSource() == null);
        System.out.println(source.getCertificates() == null);
        Certificate[] certificates = new Certificate[1];
        CodeSource explicit = new CodeSource(location, certificates);
        System.out.println(explicit.getCertificates().length);
        System.out.println(explicit.getCertificates() != certificates);
        System.out.println(explicit.getCertificates() != explicit.getCertificates());
        System.out.println(explicit.hashCode() == source.hashCode());
    }

    public static class Platform {
        public static void main(String[] args) throws Exception {
            ProtectionDomainProbe.main(args);
            JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
            URL origin = compiler.getClass().getProtectionDomain().getCodeSource().getLocation();
            System.out.println(origin.getProtocol());
            System.out.println(origin.getFile());
            System.out.println(origin.toExternalForm());
        }
    }
}
