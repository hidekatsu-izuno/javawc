import java.io.ByteArrayInputStream;
import java.util.Iterator;
import java.util.Map;
import javax.xml.crypto.*;
import javax.xml.crypto.dom.DOMCryptoContext;
import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.*;

public class XmlCryptoContextProbe extends DOMCryptoContext {
    public static void main(String[] args) throws Exception {
        XmlCryptoContextProbe dom = new XmlCryptoContextProbe();
        XMLCryptoContext c = dom;
        c.setBaseURI("https://example.org/a/");
        System.out.println(c.getBaseURI());
        c.setDefaultNamespacePrefix("ds");
        System.out.println(c.getNamespacePrefix("ns", "fallback"));
        c.putNamespacePrefix("ns", "one");
        System.out.println(c.putNamespacePrefix("ns", "two"));
        System.out.println(c.getNamespacePrefix("ns", "fallback"));
        c.setProperty("key", "first");
        c.put("key", "other");
        System.out.println(c.setProperty("key", "second"));
        System.out.println(c.get("key"));
        System.out.println(c.getProperty("key"));
        try { c.getProperty(null); } catch (NullPointerException e) { System.out.println("null name"); }
        Document d = DocumentBuilderFactory.newInstance().newDocumentBuilder().newDocument();
        Element el = d.createElement("root");
        d.appendChild(el);
        el.setAttributeNS(null, "code", "item");
        dom.setIdAttributeNS(el, null, "code");
        System.out.println(dom.getElementById("item") == el);
        Iterator<Map.Entry<String,Element>> ids = dom.iterator();
        System.out.println(ids.next().getKey());
        try { ids.remove(); } catch (UnsupportedOperationException e) { System.out.println("read-only"); }
        try { dom.setIdAttributeNS(el,null,"missing"); } catch (IllegalArgumentException e) { System.out.println("no ID"); }
        final ByteArrayInputStream stream = new ByteArrayInputStream(new byte[]{42});
        URIDereferencer deref = new URIDereferencer() {
            public Data dereference(URIReference ref, XMLCryptoContext ctx) {
                return new OctetStreamData(stream, ctx.getBaseURI(), "text/plain");
            }
        };
        c.setURIDereferencer(deref);
        OctetStreamData data = (OctetStreamData)c.getURIDereferencer().dereference(null, c);
        System.out.println(data.getURI());
        System.out.println(data.getMimeType());
        System.out.println(data.getOctetStream().read());
        URIReference ref = new URIReference() {
            public String getURI() { return "#missing"; }
            public String getType() { return null; }
        };
        Exception cause = new Exception("cause");
        URIReferenceException error = new URIReferenceException("reference", cause, ref);
        System.out.println(error.getURIReference().getURI());
        System.out.println(error.getCause() == cause);
    }
}
