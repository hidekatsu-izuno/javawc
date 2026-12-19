import jakarta.xml.bind.annotation.*;
import jakarta.xml.bind.annotation.adapters.XmlAdapter;
import jakarta.xml.bind.annotation.adapters.XmlJavaTypeAdapter;
import java.lang.annotation.Retention;
import java.lang.annotation.Target;
import java.lang.reflect.Field;
import java.util.Arrays;

@XmlAccessorType(XmlAccessType.FIELD)
@XmlAccessorOrder
@XmlType
@XmlSeeAlso({JaxbAnnotationProbe.Child.class, String.class})
public class JaxbAnnotationProbe {
    public static class Child extends JaxbAnnotationProbe {}

    public static class Adapter extends XmlAdapter<String, Integer> {
        public Integer unmarshal(String text) { return Integer.valueOf(text); }
        public String marshal(Integer value) { return value.toString(); }
    }

    @XmlElement(required = true)
    @XmlSchemaType(name = "integer")
    @XmlJavaTypeAdapter(Adapter.class)
    public Integer amount;

    @XmlElements({
        @XmlElement(name = "integer", type = Integer.class),
        @XmlElement(name = "text", type = String.class, nillable = true)
    })
    public Object choice;

    @XmlAnyElement(lax = true)
    @XmlMixed
    public Object any;

    @XmlElementRefs({@XmlElementRef, @XmlElementRef(name = "other", required = false)})
    public Object refs;

    @XmlElementDecl(name = "create")
    public Object create() { return null; }

    @XmlEnum
    public enum Mode { @XmlEnumValue("a") FIRST, SECOND }

    public static void main(String[] args) throws Exception {
        Class<?> bean = JaxbAnnotationProbe.class;
        System.out.println(Child.class.getAnnotation(XmlAccessorType.class).value());
        System.out.println(Child.class.getAnnotation(XmlAccessorOrder.class).value());
        System.out.println(Child.class.getDeclaredAnnotation(XmlAccessorType.class) == null);
        System.out.println(Child.class.getAnnotation(XmlType.class) == null);
        System.out.println(Arrays.toString(XmlAccessType.values()));
        System.out.println(XmlAccessOrder.valueOf("ALPHABETICAL"));
        System.out.println(XmlNsForm.valueOf("UNSET").ordinal());
        XmlType type = bean.getAnnotation(XmlType.class);
        System.out.println(type.name() + "/" + type.namespace() + "/" + type.factoryMethod());
        System.out.println(type.factoryClass() == XmlType.DEFAULT.class);
        String[] order = type.propOrder();
        order[0] = "changed";
        System.out.println(type.propOrder().length + "/" + type.propOrder()[0].length());
        Class<?>[] related = bean.getAnnotation(XmlSeeAlso.class).value();
        System.out.println(related[0] == Child.class && related[1] == String.class);
        Field field = bean.getField("amount");
        XmlElement element = field.getAnnotation(XmlElement.class);
        System.out.println(element.name() + "/" + element.namespace() + "/" + element.required()
                + "/" + element.nillable() + "/" + (int) element.defaultValue().charAt(0));
        System.out.println(element.type() == XmlElement.DEFAULT.class);
        XmlSchemaType schemaType = field.getAnnotation(XmlSchemaType.class);
        System.out.println(schemaType.name() + "/" + schemaType.namespace() + "/"
                + (schemaType.type() == XmlSchemaType.DEFAULT.class));
        XmlJavaTypeAdapter adapter = field.getAnnotation(XmlJavaTypeAdapter.class);
        System.out.println(adapter.value() == Adapter.class && adapter.type() == XmlJavaTypeAdapter.DEFAULT.class);
        for (XmlElement e : bean.getField("choice").getAnnotation(XmlElements.class).value()) {
            System.out.println(e.name() + "/" + e.type().getName() + "/" + e.nillable());
        }
        XmlAnyElement any = bean.getField("any").getAnnotation(XmlAnyElement.class);
        System.out.println(any.lax() && any.value() == W3CDomHandler.class);
        System.out.println(bean.getField("any").isAnnotationPresent(XmlMixed.class));
        for (XmlElementRef ref : bean.getField("refs").getAnnotation(XmlElementRefs.class).value()) {
            System.out.println(ref.name() + "/" + ref.namespace() + "/" + ref.required()
                    + "/" + (ref.type() == XmlElementRef.DEFAULT.class));
        }
        XmlElementDecl decl = bean.getMethod("create").getAnnotation(XmlElementDecl.class);
        System.out.println(decl.name() + "/" + decl.substitutionHeadNamespace() + "/"
                + decl.substitutionHeadName() + "/" + (decl.scope() == XmlElementDecl.GLOBAL.class));
        System.out.println(Mode.class.getAnnotation(XmlEnum.class).value() == String.class);
        System.out.println(Mode.class.getField("FIRST").getAnnotation(XmlEnumValue.class).value());
        System.out.println(XmlSchema.class.getField("NO_LOCATION").get(null));
        System.out.println(XmlSchema.class.getMethod("location").getDefaultValue());
        System.out.println(XmlSchema.class.getMethod("elementFormDefault").getDefaultValue());
        System.out.println(((XmlNs[]) XmlSchema.class.getMethod("xmlns").getDefaultValue()).length);
        System.out.println(XmlNs.class.getAnnotation(Target.class).value().length);
        System.out.println(XmlJavaTypeAdapter.class.getAnnotation(Retention.class).value());
    }
}
