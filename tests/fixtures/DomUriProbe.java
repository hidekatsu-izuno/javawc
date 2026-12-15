import org.w3c.dom.*;
import org.w3c.dom.bootstrap.DOMImplementationRegistry;
import org.w3c.dom.ls.*;

public class DomUriProbe {
    public static void main(String[] args) throws Exception {
        DOMImplementationLS ls = (DOMImplementationLS)
                DOMImplementationRegistry.newInstance().getDOMImplementation("LS");
        LSParser parser = ls.createLSParser(DOMImplementationLS.MODE_SYNCHRONOUS, null);
        String resource = DomUriProbe.class.getResource("/xml/sample.xml").toExternalForm();
        System.out.println("jar " + parser.parseURI(resource).getDocumentElement().getTextContent());
        String base = "http://127.0.0.1:" + args[0] + "/data/";
        LSInput in = ls.createLSInput();
        in.setBaseURI(base);
        in.setSystemId("sample.xml");
        Document doc = parser.parse(in);
        System.out.println("http " + doc.getDocumentElement().getTextContent()
                + " " + doc.getDocumentURI().equals(base + "sample.xml"));
        System.out.println("write " + ls.createLSSerializer().writeToURI(doc, base + "result.xml"));
        try {
            parser.parseURI(base + "missing");
        } catch (LSException ex) {
            System.out.println("missing " + ex.code + " " + parser.getBusy());
        }
        System.out.println("again " + parser.parseURI(base + "sample.xml").getDocumentElement().getTagName());
    }
}
