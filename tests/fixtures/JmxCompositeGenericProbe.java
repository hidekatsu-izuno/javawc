import java.beans.ConstructorProperties;
import java.util.List;
import java.util.Map;
import javax.management.openmbean.*;

public class JmxCompositeGenericProbe {
    public static class Base<T> {
        private T value;
        public T getValue() { return value; }
        public void setValue(T value) { this.value = value; }
    }
    public static class Inherited extends Base<String> {}
    public static class ListBase<T> {
        public List<T> getValue() { return null; }
        public void setValue(List<T> value) {}
    }
    public static class InheritedList extends ListBase<String> {}
    public static class Concrete extends Base<String> {
        @Override public String getValue() { return super.getValue(); }
        @Override public void setValue(String value) { super.setValue(value); }
    }
    public static class BadList {
        @ConstructorProperties("value") public BadList(List<Integer> value) {}
        public List<String> getValue() { return null; }
    }
    public static class BadNested {
        @ConstructorProperties("value") public BadNested(Map<String,List<Integer>> value) {}
        public Map<String,List<String>> getValue() { return null; }
    }
    public static class BadRaw {
        @ConstructorProperties("value") public BadRaw(List value) {}
        public List<String> getValue() { return null; }
    }
    public interface View {
        Inherited getInherited();
        InheritedList getInheritedList();
        Concrete getConcrete();
        BadList getList();
        BadNested getNested();
        BadRaw getRaw();
    }
    public static void main(String[] args) throws Throwable {
        String[] value = {"value"};
        CompositeType type = new CompositeType("item","item",value,value,new OpenType<?>[]{SimpleType.STRING});
        CompositeData item = new CompositeDataSupport(type,value,new Object[]{"ok"});
        String[] names = {"inherited","inheritedList","concrete","list","nested","raw"};
        CompositeType view = new CompositeType("view","view",names,names,new OpenType<?>[]{type,type,type,type,type,type});
        CompositeData data = new CompositeDataSupport(view,names,new Object[]{item,item,item,item,item,item});
        CompositeDataInvocationHandler handler = new CompositeDataInvocationHandler(data);
        for (String method : new String[]{"getInherited","getInheritedList","getConcrete","getList","getNested","getRaw"}) {
            System.out.println(method);
            try {
                Object result = handler.invoke(null, View.class.getMethod(method), null);
                System.out.println(((Base<?>)result).getValue());
            } catch (Exception e) {
                for (Throwable t = e; t != null; t = t.getCause())
                    System.out.println(t.getClass().getName() + "/" + t.getMessage());
            }
        }
    }
}
