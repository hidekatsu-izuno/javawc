import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.util.Properties;

public class PropertiesXmlWhitespaceProbe {
    public static void main(String[] args) throws Exception {
        Properties source = new Properties();
        source.setProperty("a b", "space");
        source.setProperty("a\tb", "tab\t");
        source.setProperty("a\nb", "LF\n");
        source.setProperty("a\rb", "CR\r");
        source.setProperty("a\r\nb", "CRLF\r\n<&");
        for (String charset : new String[]{"UTF-8", "UTF-16", "US-ASCII"}) {
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            source.storeToXML(bytes, null, charset);
            Properties copy = new Properties();
            copy.loadFromXML(new ByteArrayInputStream(bytes.toByteArray()));
            if (!source.equals(copy)) throw new AssertionError(charset + ": " + copy);
        }
        System.out.println("JDK-8394567 PASS");
    }
}
