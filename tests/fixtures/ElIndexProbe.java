import jakarta.el.*;
import java.util.*;

public class ElIndexProbe {
    static class Context extends ELContext {
        public ELResolver getELResolver() { return null; }
        public FunctionMapper getFunctionMapper() { return null; }
        public VariableMapper getVariableMapper() { return null; }
    }

    static void probe(ELResolver resolver, Object base) {
        ELContext c = new Context();
        c.addEvaluationListener(new EvaluationListener() {
            public void propertyResolved(ELContext context, Object bean, Object property) {
                System.out.println("listener " + property);
            }
        });
        System.out.println(resolver.getCommonPropertyType(c, base) + ":" + c.isPropertyResolved());
        for (Object key : new Object[] {0, "1", 1.75, -1, 2L, false, true, (char) 1, "bad", null}) {
            c.setPropertyResolved(false);
            try { System.out.print(resolver.getValue(c, base, key)); }
            catch (IllegalArgumentException e) { System.out.print(e.getClass().getName()); }
            System.out.println(":" + c.isPropertyResolved());
        }
        System.out.println(resolver.getType(c, base, "0") + ":" + resolver.isReadOnly(c, base, 0));
        try { resolver.setValue(c, base, "1", 8); }
        catch (ClassCastException e) { System.out.println("component mismatch"); }
        System.out.println(resolver.getValue(c, base, 1));
        try { resolver.setValue(c, base, 10, 9); }
        catch (ClassCastException e) { System.out.println("type first"); }
        catch (PropertyNotFoundException e) { System.out.println("outside"); }
        try { resolver.getType(c, base, -1); }
        catch (PropertyNotFoundException e) { System.out.println("bounds"); }
    }

    public static void main(String[] args) {
        int[] values = {1, 2};
        probe(new ListELResolver(), new ArrayList<>(List.of(1, 2)));
        probe(new ArrayELResolver(), values);
        probe(new ArrayELResolver(), new Integer[] {1, 2});
        ELContext c = new Context();
        ELResolver array = new ArrayELResolver();
        System.out.println(array.getValue(c, values, "length") + ":" + array.getType(c, values, "length")
                + ":" + array.isReadOnly(c, values, "length"));
        try { array.setValue(c, values, "length", 1); }
        catch (PropertyNotWritableException e) { System.out.println("length"); }
        try { new ArrayELResolver(true).setValue(c, values, 0, 0); }
        catch (PropertyNotWritableException e) { System.out.println("readonly"); }
        try { array.setValue(c, new String[2], 1, 1); }
        catch (ClassCastException e) { System.out.println("wrong type"); }
        List<Integer> locked = Collections.unmodifiableList(new ArrayList<>(List.of(1)));
        ELResolver list = new ListELResolver();
        System.out.println(list.getType(c, locked, 0) + ":" + list.isReadOnly(c, locked, 0));
        try { list.setValue(c, locked, 0, 2); }
        catch (PropertyNotWritableException e) { System.out.println(e.getCause() == null); }
    }
}
