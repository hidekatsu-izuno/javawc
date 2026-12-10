import java.lang.reflect.Method;
import java.util.Hashtable;
import javax.naming.Binding;
import javax.naming.Context;
import javax.naming.Name;
import javax.naming.NameClassPair;
import javax.naming.NameParser;
import javax.naming.NamingEnumeration;
import javax.naming.NamingException;
import javax.naming.spi.ObjectFactory;

public class JndiContextProbe {
    private static final class Entries implements NamingEnumeration<Binding> {
        private Binding entry = new Binding("app", "payload");

        public Binding next() throws NamingException {
            if (entry == null) {
                throw new NamingException("exhausted");
            }
            Binding result = entry;
            entry = null;
            return result;
        }

        public Binding nextElement() {
            try {
                return next();
            } catch (NamingException exhausted) {
                throw new java.util.NoSuchElementException();
            }
        }

        public boolean hasMore() {
            return entry != null;
        }

        public boolean hasMoreElements() {
            return hasMore();
        }

        public void close() {
            entry = null;
        }
    }

    public static void main(String[] args) throws Exception {
        NameClassPair pair = new NameClassPair("item", "example.Service", false);
        System.out.println(pair + ":" + pair.isRelative());
        try {
            pair.getNameInNamespace();
        } catch (UnsupportedOperationException expected) {
            System.out.println(expected.getClass().getSimpleName());
        }
        pair.setName("renamed");
        pair.setClassName(null);
        pair.setNameInNamespace("java:comp/env/renamed");
        pair.setRelative(true);
        System.out.println(pair + ":" + pair.getNameInNamespace());

        Binding binding = new Binding("first", Integer.valueOf(42), false);
        System.out.println(binding + ":" + binding.getObject());
        binding.setClassName("override");
        binding.setObject("second");
        System.out.println(binding);
        binding.setClassName(null);
        System.out.println(binding.getClassName());
        binding.setObject(null);
        System.out.println(binding);
        Binding named = new Binding("n", "custom", null, true);
        System.out.println(named);

        ObjectFactory factory = (value, name, context, env) -> env.get(value);
        Hashtable<String, String> env = new Hashtable<>();
        env.put("test", "lookup-result");
        System.out.println(factory.getObjectInstance("test", null, null, env));
        NameParser parser = name -> {
            throw new NamingException(name);
        };
        try {
            parser.parse("invalid");
        } catch (NamingException expected) {
            System.out.println(expected.getMessage());
        }
        NamingEnumeration<Binding> entries = new Entries();
        System.out.println(entries.hasMore() + ":" + entries.next() + ":" + entries.hasMore());
        entries.close();
        try {
            entries.next();
        } catch (NamingException expected) {
            System.out.println(expected.getMessage());
        }

        Method factoryMethod = ObjectFactory.class.getMethod(
                "getObjectInstance", Object.class, Name.class, Context.class, Hashtable.class);
        System.out.println(factoryMethod.getGenericParameterTypes()[3].getTypeName());
        System.out.println(factoryMethod.getExceptionTypes()[0].getName());
        System.out.println(Context.class.getMethod("list", String.class).getGenericReturnType().getTypeName());
        System.out.println(Context.class.getMethod("listBindings", Name.class).getGenericReturnType().getTypeName());
        System.out.println(Context.class.getField("INITIAL_CONTEXT_FACTORY").get(null));
        System.out.println(NamingEnumeration.class.getTypeParameters()[0].getName());
        System.out.println(NamingEnumeration.class.getGenericInterfaces()[0].getTypeName());
        System.out.println(NamingEnumeration.class.getMethod("next").getGenericReturnType().getTypeName());
    }
}
