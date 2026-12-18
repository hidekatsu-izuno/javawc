import java.io.StringReader;
import javax.xml.XMLConstants;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.*;
import org.w3c.dom.TypeInfo;
import org.xml.sax.*;
import org.xml.sax.ext.Attributes2;
import org.xml.sax.helpers.*;

public class XmlValidationEventsProbe extends DefaultHandler {
    static final String NS=XMLConstants.W3C_XML_SCHEMA_NS_URI;
    static final String XSD="<x:schema xmlns:x='"+NS+"'>"
        +"<x:element name='r'><x:complexType><x:sequence>"
        +"<x:element name='n' type='x:int' maxOccurs='unbounded'/>"
        +"<x:element name='s' type='x:token' minOccurs='0' default='ok'/>"
        +"</x:sequence><x:attribute name='id' type='x:ID' use='required'/>"
        +"<x:attribute name='color' type='x:token' default='blue'/>"
        +"</x:complexType></x:element></x:schema>";
    TypeInfoProvider types;
    boolean fail;
    TypeInfo saved;
    String type(TypeInfo t) {
        return t==null?"-":t.getTypeNamespace()+"/"+t.getTypeName();
    }
    public void startElement(String uri,String local,String q,Attributes a) throws SAXException {
        System.out.println("start "+q+" "+type(types.getElementTypeInfo())+" "+a.getLength()+" "+(a instanceof Attributes2));
        for(int i=0;i<a.getLength();i++) {
            TypeInfo t=types.getAttributeTypeInfo(i);
            System.out.println(a.getQName(i)+"="+a.getValue(i)+" "+a.getType(i)+" "+type(t)+" "+types.isIdAttribute(i)+" "+types.isSpecified(i));
            if(types.isIdAttribute(i)) saved=t;
        }
        try {types.getAttributeTypeInfo(a.getLength());} catch(Exception e) {System.out.println(e.getClass().getSimpleName());}
        if(fail) throw new SAXException("callback");
    }
    public void characters(char[] ch,int off,int len) {System.out.println("text "+new String(ch,off,len));}
    public void endElement(String uri,String local,String q) {
        System.out.println("end "+q+" "+type(types.getElementTypeInfo()));
        try {types.isSpecified(0);} catch(Exception e) {System.out.println(e.getClass().getSimpleName());}
    }
    public void error(SAXParseException e) {System.out.println("error "+e.getLineNumber()+" "+e.getMessage());}
    void run(ValidatorHandler h, boolean bad) throws Exception {
        types=h.getTypeInfoProvider();
        h.setErrorHandler(this);
        h.setContentHandler(this);
        LocatorImpl locator=new LocatorImpl();
        locator.setLineNumber(7);
        h.setDocumentLocator(locator);
        h.startDocument();
        AttributesImpl a=new AttributesImpl();
        if(!bad) a.addAttribute("","id","id","CDATA","  abc  ");
        h.startElement("","r","r",a);
        System.out.println("original "+a.getLength()+" "+a.getValue("id"));
        a.clear();
        h.startElement("","n","n",a);
        char[] text=(bad?"xx":"42").toCharArray();
        h.characters(text,0,1);
        h.characters(text,1,1);
        locator.setLineNumber(9);
        h.endElement("","n","n");
        h.startElement("","s","s",a);
        h.endElement("","s","s");
        h.endElement("","r","r");
        h.endDocument();
        if(saved!=null) System.out.println("saved "+type(saved)+" "+saved.isDerivedFrom(NS,"string",TypeInfo.DERIVATION_RESTRICTION));
    }
    public static void main(String[] args) throws Exception {
        SchemaFactory f=SchemaFactory.newInstance(NS);
        ValidatorHandler h=f.newSchema(new StreamSource(new StringReader(XSD))).newValidatorHandler();
        XmlValidationEventsProbe p=new XmlValidationEventsProbe();
        p.run(h,false);
        p.run(h,true);
        p.fail=true;
        try {p.run(h,false);} catch(SAXException e){System.out.println(e.getMessage());}
        try {System.out.println(p.types.getElementTypeInfo());} catch(IllegalStateException e){System.out.println("outside");}
    }
}
