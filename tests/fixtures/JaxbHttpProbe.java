import jakarta.xml.bind.JAXB;
import jakarta.xml.bind.JAXBContext;
import jakarta.xml.bind.annotation.XmlRootElement;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import javax.xml.transform.stream.StreamSource;

public class JaxbHttpProbe {
    @XmlRootElement
    public static class Entry {
        public String text;
    }

    public static void main(String[] args) throws Exception {
        URI base = URI.create("http://127.0.0.1:" + args[0]);
        Entry entry = JAXB.unmarshal(base.resolve("/input").toURL(), Entry.class);
        System.out.println(entry.text);
        // Observe the reference implementation's buffered URL connection.
        JAXB.marshal(entry, base.resolve("/direct").toURL());

        var context = JAXBContext.newInstance(Entry.class);
        var reader = context.createUnmarshaller();
        String id = base.resolve("/source").toString();
        System.out.println(reader.unmarshal(new StreamSource(id), Entry.class).getValue().text);
        System.out.println(((Entry) reader.unmarshal(new org.xml.sax.InputSource(base.resolve("/sax").toString()))).text);
        var payload = new ByteArrayOutputStream();
        context.createMarshaller().marshal(entry, payload);
        var request = HttpRequest.newBuilder(base.resolve("/submit"))
                .header("Content-Type", "application/xml")
                .POST(HttpRequest.BodyPublishers.ofByteArray(payload.toByteArray())).build();
        var client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).build();
        var response = client.send(request, HttpResponse.BodyHandlers.ofByteArray());
        var result = JAXB.unmarshal(new ByteArrayInputStream(response.body()), Entry.class);
        System.out.println(response.statusCode() + "/" + result.text);
    }
}
