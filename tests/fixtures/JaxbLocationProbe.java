import jakarta.xml.bind.DataBindingException;
import jakarta.xml.bind.JAXB;
import jakarta.xml.bind.JAXBContext;
import jakarta.xml.bind.annotation.XmlRootElement;
import java.io.File;
import java.io.ByteArrayOutputStream;
import java.io.ByteArrayInputStream;
import java.io.OutputStream;
import java.net.URLConnection;
import java.net.URLStreamHandler;
import java.net.URI;
import java.net.URL;

public class JaxbLocationProbe {
    @XmlRootElement
    public static class Entry {
        public String label;
    }
    static class Sink extends URLStreamHandler {
        final ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        @Override protected URLConnection openConnection(URL location) {
            return new URLConnection(location) {
                public void connect() {
                    if (!getDoOutput() || getDoInput()) throw new AssertionError();
                    connected = true;
                }
                public OutputStream getOutputStream() {
                    if (!connected) throw new AssertionError();
                    return bytes;
                }
            };
        }
    }

    public static void main(String[] args) throws Exception {
        File dir = new File(args[0]);
        File file = new File(dir, "entry.xml");
        Entry entry = new Entry();
        entry.label = "first & <A>";
        JAXB.marshal(entry, file);
        URI uri = file.toURI();
        URL url = uri.toURL();
        System.out.println(JAXB.unmarshal(file, Entry.class).label);
        System.out.println(JAXB.unmarshal(uri, Entry.class).label);
        System.out.println(JAXB.unmarshal(url, Entry.class).label);
        System.out.println(JAXB.unmarshal(uri.toString(), Entry.class).label);

        JAXBContext context = JAXBContext.newInstance(Entry.class);
        entry.label = "東京";
        context.createMarshaller().marshal(entry, file);
        var reader = context.createUnmarshaller();
        System.out.println(((Entry) reader.unmarshal(file)).label);
        System.out.println(((Entry) reader.unmarshal(url)).label);

        System.out.println(((Entry) reader.unmarshal(new javax.xml.transform.stream.StreamSource(file))).label);
        System.out.println(((Entry) reader.unmarshal(new org.xml.sax.InputSource(file.getPath()))).label);
        String spaced = new File(dir, "with space.xml").getPath();
        JAXB.marshal(entry, spaced);
        System.out.println(JAXB.unmarshal(spaced, Entry.class).label);
        try {
            JAXB.unmarshal("relative.xml", Entry.class);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("relative URI");
        }
        try {
            JAXB.unmarshal(new File(dir, "missing.xml"), Entry.class);
            throw new AssertionError();
        } catch (DataBindingException expected) {
            System.out.println("missing");
        }
        Sink sink = new Sink();
        JAXB.marshal(entry, new URL(null, "memory://sink/doc.xml", sink));
        System.out.println(JAXB.unmarshal(new ByteArrayInputStream(sink.bytes.toByteArray()), Entry.class).label);
        // The JDK's file URL connection rejects output, even for writable files.
        try {
            JAXB.marshal(entry, url);
            throw new AssertionError();
        } catch (DataBindingException expected) {
            System.out.println("URL output rejected");
        }
        try {
            JAXB.marshal(entry, uri);
            throw new AssertionError();
        } catch (DataBindingException expected) {
            System.out.println("URI output rejected");
        }
    }
}
