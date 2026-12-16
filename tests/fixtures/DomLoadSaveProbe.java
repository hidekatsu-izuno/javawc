import org.w3c.dom.*;
import org.w3c.dom.bootstrap.DOMImplementationRegistry;
import org.w3c.dom.ls.*;
import org.w3c.dom.traversal.NodeFilter;

public class DomLoadSaveProbe {
    static void interrupt(DOMImplementationLS ls, final boolean onStart) {
        LSParser parser = ls.createLSParser(DOMImplementationLS.MODE_SYNCHRONOUS, null);
        LSInput input = ls.createLSInput();
        input.setStringData("<r><group>before<stop>inside</stop>after</group><late/></r><!--tail-->");
        parser.setFilter(new LSParserFilter() {
            public int getWhatToShow() { return NodeFilter.SHOW_ELEMENT; }
            public short startElement(Element e) {
                return onStart && "stop".equals(e.getTagName()) ? FILTER_INTERRUPT : FILTER_ACCEPT;
            }
            public short acceptNode(Node n) {
                return !onStart && "stop".equals(n.getNodeName()) ? FILTER_INTERRUPT : FILTER_ACCEPT;
            }
        });
        Document partial = parser.parse(input);
        Element root = partial.getDocumentElement();
        System.out.println("interrupt " + onStart + ":" + root.getTextContent() + ":"
                + root.getLastChild().getNodeName() + ":" + (partial.getLastChild() == root)
                + ":" + parser.getBusy());
        parser.setFilter(null);
        System.out.println("reuse " + parser.parse(input).getDocumentElement().getTextContent());
    }

    public static void main(String[] args) throws Exception {
        DOMImplementationLS ls = (DOMImplementationLS)
                DOMImplementationRegistry.newInstance().getDOMImplementation("LS");
        for (String schema : new String[] {null, "http://www.w3.org/2001/XMLSchema",
                "http://www.w3.org/TR/REC-xml", "urn:unsupported"}) {
            try {
                DOMConfiguration config = ls.createLSParser(
                        DOMImplementationLS.MODE_SYNCHRONOUS, schema).getDomConfig();
                config.setParameter("schema-type", "urn:unsupported");
                System.out.println("schema " + config.getParameter("schema-type")
                        + ":" + config.canSetParameter("schema-type", schema)
                        + ":" + config.canSetParameter("schema-type", "urn:unsupported")
                        + ":" + config.getParameter("entities")
                        + ":" + config.getParameter("cdata-sections"));
            } catch (DOMException ex) {
                System.out.println("schema error " + ex.code);
            }
        }
        interrupt(ls, true);
        interrupt(ls, false);
        LSParser parser = ls.createLSParser(DOMImplementationLS.MODE_SYNCHRONOUS, null);
        LSSerializer writer = ls.createLSSerializer();
        System.out.println("config " + (parser.getDomConfig() == parser.getDomConfig())
                + ":" + (writer.getDomConfig() == writer.getDomConfig()));
        parser.abort();
        LSParserFilter filter = new LSParserFilter() {
            public int getWhatToShow() { return NodeFilter.SHOW_ELEMENT; }
            public short startElement(Element e) {
                if ("drop".equals(e.getTagName())) return FILTER_REJECT;
                if ("lift".equals(e.getTagName())) return FILTER_SKIP;
                return FILTER_ACCEPT;
            }
            public short acceptNode(Node n) { return FILTER_ACCEPT; }
        };
        parser.setFilter(filter);
        LSInput input = ls.createLSInput();
        input.setStringData("<r><drop>bad</drop><lift><a>yes</a></lift><hide>hidden</hide></r>");
        Document document = parser.parse(input);
        System.out.println("parsed " + (parser.getFilter() == filter) + ":" + parser.getBusy()
                + ":" + document.getDocumentElement().getFirstChild().getNodeName()
                + ":" + document.getDocumentElement().getTextContent());
        try {
            parser.parseWithContext(input, document.getDocumentElement(), LSParser.ACTION_APPEND_AS_CHILDREN);
        } catch (DOMException ex) { System.out.println("context " + ex.code); }
        final Node hidden = document.getDocumentElement().getLastChild();
        final int[] callbacks = new int[2];
        hidden.setUserData("token", "original", new UserDataHandler() {
            public void handle(short op, String key, Object data, Node src, Node dst) {
                if (op == NODE_CLONED) callbacks[0]++;
            }
        });
        LSSerializerFilter omit = new LSSerializerFilter() {
            public int getWhatToShow() { return NodeFilter.SHOW_ELEMENT; }
            public short acceptNode(Node node) {
                if (node == hidden && node.getOwnerDocument() == document
                        && "original".equals(node.getUserData("token"))) {
                    callbacks[1]++;
                    return FILTER_REJECT;
                }
                return FILTER_ACCEPT;
            }
        };
        writer.setFilter(omit);
        String xml = writer.writeToString(document);
        System.out.println("serialized " + (writer.getFilter() == omit) + ":"
                + xml.contains("<a>yes</a>") + ":" + xml.contains("hidden") + ":" + xml.contains("<hide>"));
        System.out.println("filter identity " + callbacks[0] + ":" + (callbacks[1] > 0)
                + ":" + (hidden == document.getDocumentElement().getLastChild()));
        writer.setFilter(null);
        parser.setFilter(null);
        System.out.println("original " + writer.writeToString(document).contains("hidden"));
        if (args.length > 0) {
            System.out.println("uri " + ls.createLSSerializer().writeToURI(document, args[0]) + ":"
                    + parser.parseURI(args[0]).getDocumentElement().getTextContent());
            LSOutput out = ls.createLSOutput();
            out.setSystemId(args[0] + ".second");
            out.setEncoding("UTF-8");
            LSInput file = ls.createLSInput();
            file.setSystemId(out.getSystemId());
            try {
                parser.parse(file);
            } catch (LSException ex) {
                System.out.println("missing " + ex.code + ":" + parser.getBusy());
            }
            document.getDocumentElement().setTextContent("second \u03c0");
            System.out.println("file " + ls.createLSSerializer().write(document, out) + ":"
                    + parser.parse(file).getDocumentElement().getTextContent());
            LSInput relative = ls.createLSInput();
            relative.setStringData("");
            relative.setBaseURI(args[0]);
            relative.setSystemId(args[0].substring(args[0].lastIndexOf('/') + 1) + ".second");
            Document resolved = parser.parse(relative);
            System.out.println("relative " + resolved.getDocumentElement().getTextContent()
                    + ":" + resolved.getDocumentURI().endsWith(".second"));
            file.setStringData("<alternate/>");
            System.out.println("priority " + parser.parse(file).getDocumentElement().getTagName());
            file.setByteStream(new java.io.ByteArrayInputStream("<bytes/>".getBytes("UTF-8")));
            file.setCharacterStream(new java.io.StringReader("<chars/>"));
            System.out.println("chars " + parser.parse(file).getDocumentElement().getTagName());
            file.setCharacterStream(null);
            System.out.println("bytes " + parser.parse(file).getDocumentElement().getTagName());
            file.setByteStream(null);
            java.io.StringWriter buffer = new java.io.StringWriter();
            java.io.ByteArrayOutputStream bytes = new java.io.ByteArrayOutputStream();
            out.setByteStream(bytes);
            out.setCharacterStream(buffer);
            document.getDocumentElement().setTextContent("in memory");
            ls.createLSSerializer().write(document, out);
            file.setStringData(null);
            System.out.println("writer " + buffer.toString().contains("in memory") + ":" + bytes.size());
            out.setCharacterStream(null);
            ls.createLSSerializer().write(document, out);
            System.out.println("stream " + bytes.toString("UTF-8").contains("in memory") + ":"
                    + parser.parse(file).getDocumentElement().getTextContent());
        }
    }
}
