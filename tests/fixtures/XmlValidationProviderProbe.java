import javax.xml.transform.Source;
import javax.xml.validation.*;
import org.w3c.dom.TypeInfo;
import org.w3c.dom.ls.LSResourceResolver;
import org.xml.sax.*;
import org.xml.sax.helpers.DefaultHandler;

public class XmlValidationProviderProbe {
    public static class Factory extends SchemaFactory {
        public boolean isSchemaLanguageSupported(String lang) { return "urn:probe".equals(lang); }
        public ErrorHandler getErrorHandler() { return null; }
        public void setErrorHandler(ErrorHandler h) {}
        public LSResourceResolver getResourceResolver() { return null; }
        public void setResourceResolver(LSResourceResolver h) {}
        public Schema newSchema(Source[] input) { return newSchema(); }
        public Schema newSchema() {
            return new Schema() {
                public Validator newValidator() { return null; }
                public ValidatorHandler newValidatorHandler() { return new Handler(); }
            };
        }
    }
    static class Info extends TypeInfoProvider {
        public TypeInfo getElementTypeInfo() { return null; }
        public TypeInfo getAttributeTypeInfo(int i) { return null; }
        public boolean isSpecified(int i) { return i == 0; }
        public boolean isIdAttribute(int i) { return i == 1; }
    }
    static class Handler extends ValidatorHandler {
        ContentHandler out;
        public void setContentHandler(ContentHandler h) { out = h; }
        public ContentHandler getContentHandler() { return out; }
        public TypeInfoProvider getTypeInfoProvider() { return new Info(); }
        public ErrorHandler getErrorHandler() { return null; }
        public void setErrorHandler(ErrorHandler h) {}
        public LSResourceResolver getResourceResolver() { return null; }
        public void setResourceResolver(LSResourceResolver h) {}
        public void setDocumentLocator(Locator loc) {}
        public void startDocument() throws SAXException { out.startDocument(); }
        public void endDocument() throws SAXException { out.endDocument(); }
        public void startPrefixMapping(String p, String u) {}
        public void endPrefixMapping(String p) {}
        public void startElement(String u, String l, String q, Attributes a) {}
        public void endElement(String u, String l, String q) {}
        public void characters(char[] a, int off, int n) {}
        public void ignorableWhitespace(char[] a, int off, int n) {}
        public void processingInstruction(String name, String data) {}
        public void skippedEntity(String name) {}
    }
    public static void main(String[] args) throws Exception {
        Exception cause = new Exception("cause");
        for (SchemaFactoryConfigurationError e : new SchemaFactoryConfigurationError[]{
                new SchemaFactoryConfigurationError(), new SchemaFactoryConfigurationError("text"),
                new SchemaFactoryConfigurationError(cause), new SchemaFactoryConfigurationError("both", cause)}) {
            System.out.println(e.getMessage() + "/" + (e.getCause() == cause));
        }
        SchemaFactoryLoader loader = new SchemaFactoryLoader() {
            public SchemaFactory newFactory(String lang) {
                return SchemaFactory.newInstance(lang, "XmlValidationProviderProbe$Factory", null);
            }
        };
        SchemaFactory f = loader.newFactory("urn:probe");
        System.out.println(f instanceof Factory);
        try { loader.newFactory("urn:unsupported"); }
        catch (IllegalArgumentException e) { System.out.println("unsupported"); }
        ValidatorHandler h = f.newSchema().newValidatorHandler();
        h.setContentHandler(new DefaultHandler() {
            public void startDocument() { System.out.println("start"); }
            public void endDocument() { System.out.println("end"); }
        });
        h.startDocument();
        h.endDocument();
        System.out.println(h.getTypeInfoProvider().isSpecified(0));
        System.out.println(h.getTypeInfoProvider().isIdAttribute(1));
        try { h.getProperty("unknown"); }
        catch (SAXNotRecognizedException e) { System.out.println("unknown"); }
    }
}
