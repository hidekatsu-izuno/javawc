import jakarta.xml.bind.*;
import javax.xml.namespace.QName;

public class JaxbElementProbe extends JAXBElement<Number> {
    static int changes;
    JaxbElementProbe(QName name) {
        super(name, Number.class, null, 7);
    }
    @Override public void setValue(Number n) {
        changes++;
        super.setValue(n);
    }
    void show() {
        System.out.println(name + "/" + declaredType + "/" + (scope == GlobalScope.class)
                + "/" + value + "/" + nil + "/" + isTypeSubstituted() + "/" + isNil());
    }
    public static void main(String[] args) throws Exception {
        QName name = new QName("urn:example", "x");
        JaxbElementProbe x = new JaxbElementProbe(name);
        x.show();
        x.setNil(true);
        x.show();
        x.setValue(null);
        x.setNil(false);
        x.show();
        System.out.println(changes);
        System.out.println(x.getScope() == GlobalScope.class && x.isGlobalScope());
        JAXBElement<String> text = new JAXBElement<>(name, String.class, "value");
        System.out.println(text.getName() == name && text.getDeclaredType() == String.class
                && !text.isTypeSubstituted() && text.getScope() == GlobalScope.class);
        System.out.println(JAXBIntrospector.getValue(text) + "/" + JAXBIntrospector.getValue(7));
        JAXBElement<String> local = new JAXBElement<>(name, String.class, JaxbElementProbe.class, null);
        System.out.println(!local.isGlobalScope() && local.getScope() == JaxbElementProbe.class);
        try { new JAXBElement<>(null, String.class, ""); }
        catch (IllegalArgumentException expected) { System.out.println("missing name"); }
        try { new JAXBElement<>(name, null, ""); }
        catch (IllegalArgumentException expected) { System.out.println("missing type"); }
        System.out.println(new JAXBPermission("setDatatypeConverter").getName());
        System.out.println(ValidationEvent.class.getField("FATAL_ERROR").getInt(null));
    }
}
