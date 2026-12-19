import java.io.ByteArrayOutputStream;
import java.io.StringWriter;
import javax.xml.transform.Result;
import javax.xml.transform.stream.StreamResult;
import javax.xml.transform.sax.SAXResult;
import org.xml.sax.helpers.DefaultHandler;
import jakarta.xml.bind.Marshaller;
import jakarta.xml.bind.PropertyException;
import jakarta.xml.bind.helpers.AbstractMarshallerImpl;
import jakarta.xml.bind.helpers.DefaultValidationEventHandler;

public class JaxbHelperWriterProbe extends AbstractMarshallerImpl {
    private Result result;

    @Override public void marshal(Object value, Result target) {
        result = target;
        System.out.println(value);
    }

    @Override protected void setEncoding(String encoding) {
        super.setEncoding("chosen-" + encoding);
    }

    public static void main(String[] args) throws Exception {
        JaxbHelperWriterProbe self = new JaxbHelperWriterProbe();
        Marshaller writer = self;
        System.out.println(writer.getProperty(Marshaller.JAXB_ENCODING));
        System.out.println(self.getJavaEncoding("UTF-8"));
        System.out.println(writer.getProperty(Marshaller.JAXB_FORMATTED_OUTPUT));
        System.out.println(writer.getProperty(Marshaller.JAXB_SCHEMA_LOCATION));
        writer.setProperty(Marshaller.JAXB_ENCODING, "ASCII");
        writer.setProperty(Marshaller.JAXB_SCHEMA_LOCATION, "urn:demo schema.xsd");
        writer.setProperty(Marshaller.JAXB_NO_NAMESPACE_SCHEMA_LOCATION, "local.xsd");
        writer.setProperty(Marshaller.JAXB_FORMATTED_OUTPUT, true);
        writer.setProperty(Marshaller.JAXB_FRAGMENT, true);
        System.out.println(self.getEncoding());
        System.out.println(self.getSchemaLocation());
        System.out.println(self.getNoNSSchemaLocation());
        System.out.println(self.isFormattedOutput() && self.isFragment());
        try { writer.setProperty(Marshaller.JAXB_FRAGMENT, "true"); }
        catch (PropertyException e) { System.out.println("invalid type"); }
        try { writer.getProperty("unknown"); }
        catch (PropertyException e) { System.out.println("unknown"); }
        try { writer.getProperty(null); }
        catch (IllegalArgumentException e) { System.out.println("null"); }
        var first = writer.getEventHandler();
        System.out.println(first instanceof DefaultValidationEventHandler);
        writer.setEventHandler(null);
        System.out.println(first != writer.getEventHandler());
        writer.setEventHandler(first);
        System.out.println(first == writer.getEventHandler());
        StringWriter text = new StringWriter();
        writer.marshal("text", text);
        System.out.println(((StreamResult) self.result).getWriter() == text);
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        writer.marshal("bytes", bytes);
        System.out.println(((StreamResult) self.result).getOutputStream() == bytes);
        DefaultHandler handler = new DefaultHandler();
        writer.marshal("sax", handler);
        System.out.println(((SAXResult) self.result).getHandler() == handler);
        try { writer.marshal(null, text); }
        catch (IllegalArgumentException e) { System.out.println("null source"); }
        try { writer.getNode("root"); }
        catch (UnsupportedOperationException e) { System.out.println("unsupported"); }
    }
}
