import java.util.*;
import javax.management.*;

public class JmxAttributeListProbe {
    @SuppressWarnings({"unchecked", "rawtypes"})
    public static void main(String[] args) throws Exception {
        Attribute a = new Attribute("a", 1);
        Attribute b = new Attribute("b", 2);
        List<Attribute> input = new ArrayList<>();
        input.add(a);
        AttributeList attributes = new AttributeList(input);
        input.clear();
        AttributeList copy = new AttributeList(attributes);
        attributes.add(0, b);
        System.out.println(attributes.addAll(copy));
        System.out.println(copy.addAll(1, attributes));
        System.out.println(copy.size());
        System.out.println(copy.asList().get(1).getName());
        List<Object> raw = attributes;
        System.out.println(raw.add(b));
        raw.add(1, a);
        System.out.println(raw.set(0, a) == b);
        System.out.println(raw.addAll(Collections.singletonList(b)));
        System.out.println(raw.addAll(1, Collections.singletonList(a)));
        System.out.println(attributes.asList() == (Object)raw);
        int size = raw.size();
        try { raw.addAll(Arrays.asList(a, "bad")); }
        catch (IllegalArgumentException ex) { System.out.println(ex.getMessage()); }
        System.out.println(raw.size() == size);
        try { raw.set(0, "bad"); }
        catch (IllegalArgumentException ex) { System.out.println("checked"); }
        try { attributes.add(-1, b); }
        catch (RuntimeOperationsException ex) { System.out.println(ex.getCause() instanceof IndexOutOfBoundsException); }
        AttributeList legacy = new AttributeList();
        legacy.add("bad");
        try { legacy.asList(); }
        catch (IllegalArgumentException ex) { System.out.println("tainted"); }
        legacy.clear();
        System.out.println(legacy.asList().size());
        try { new AttributeList((List<Attribute>)null); }
        catch (IllegalArgumentException ex) { System.out.println(ex.getMessage()); }

        StringBuilder label = new StringBuilder("start");
        BadAttributeValueExpException wrong = new BadAttributeValueExpException(label);
        label.append("end");
        System.out.println(wrong.toString());
        System.out.println(new BadAttributeValueExpException(null).toString());
        StringValueExp value = new StringValueExp("x");
        BadBinaryOpValueExpException binary = new BadBinaryOpValueExpException(value);
        System.out.println(binary.getExp() == value);
        System.out.println(binary.toString());
        BadStringOperationException op = new BadStringOperationException("minus");
        System.out.println(op.getMessage() == null);
        System.out.println(op.toString());
        System.out.println(new InvalidApplicationException(value).getMessage() == null);
    }
}
