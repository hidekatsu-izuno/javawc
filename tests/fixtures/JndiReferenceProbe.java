import java.io.Serializable;
import java.util.Arrays;
import java.util.Enumeration;
import java.util.Vector;
import javax.naming.BinaryRefAddr;
import javax.naming.InvalidNameException;
import javax.naming.Name;
import javax.naming.NamingException;
import javax.naming.RefAddr;
import javax.naming.Reference;
import javax.naming.Referenceable;
import javax.naming.StringRefAddr;

public class JndiReferenceProbe {
    private static final class DataSourceLike implements Referenceable {
        public Reference getReference() {
            Reference ref = new Reference(getClass().getName(), "example.Factory", null);
            ref.add(new StringRefAddr("url", "jdbc:example:local"));
            ref.add(new StringRefAddr("user", "fixture-user"));
            ref.add(new StringRefAddr("password", ""));
            ref.add(new StringRefAddr("loginTimeout", "12"));
            ref.add(new StringRefAddr("description", null));
            return ref;
        }
    }

    private static final class ReferenceWithFields extends Reference {
        ReferenceWithFields(RefAddr address) {
            super("before", address, "before", "file:/example");
            className = "after";
            classFactory = "example.ReplacementFactory";
            addrs.addElement(new StringRefAddr("extra", "direct Vector write"));
        }
    }

    private static final class MutableAddress extends RefAddr {
        private String content;

        MutableAddress(String type, String content) {
            super(type);
            this.content = content;
        }

        public Object getContent() {
            return content;
        }

        public String getType() {
            return "presented-" + addrType;
        }
    }

    private static final class NameParts implements Name {
        private final Vector<String> parts = new Vector<>();

        NameParts(String... values) {
            for (String value : values) {
                parts.addElement(value);
            }
        }

        public int size() { return parts.size(); }
        public boolean isEmpty() { return parts.isEmpty(); }
        public Enumeration<String> getAll() { return parts.elements(); }
        public String get(int index) { return parts.elementAt(index); }
        public Name getPrefix(int end) { return slice(0, end); }
        public Name getSuffix(int start) { return slice(start, size()); }

        private NameParts slice(int start, int end) {
            NameParts result = new NameParts();
            for (int i = start; i < end; i++) {
                result.parts.addElement(get(i));
            }
            return result;
        }

        public Object clone() { return slice(0, size()); }
        public int compareTo(Object other) { return toString().compareTo(other.toString()); }
        public boolean startsWith(Name prefix) {
            return prefix.size() <= size() && getPrefix(prefix.size()).toString().equals(prefix.toString());
        }
        public boolean endsWith(Name suffix) {
            return suffix.size() <= size() && getSuffix(size() - suffix.size()).toString().equals(suffix.toString());
        }
        public Name addAll(Name name) throws InvalidNameException { return addAll(size(), name); }
        public Name addAll(int position, Name name) throws InvalidNameException {
            for (Enumeration<String> values = name.getAll(); values.hasMoreElements();) {
                add(position++, values.nextElement());
            }
            return this;
        }
        public Name add(String value) throws InvalidNameException { return add(size(), value); }
        public Name add(int position, String value) throws InvalidNameException {
            if ("!".equals(value)) {
                throw new InvalidNameException(value);
            }
            parts.insertElementAt(value, position);
            return this;
        }
        public Object remove(int position) { return parts.remove(position); }
        public String toString() {
            StringBuilder result = new StringBuilder();
            for (int i = 0; i < size(); i++) {
                if (i > 0) {
                    result.append('/');
                }
                result.append(get(i));
            }
            return result.toString();
        }
    }

    private static String singleLine(String value) {
        return value.replace('\n', '|');
    }

    private static void references(Referenceable source) throws NamingException {
        Reference ref = source.getReference();
        System.out.println(ref.getClassName() + ":" + ref.getFactoryClassName()
                + ":" + ref.getFactoryClassLocation());
        System.out.println(singleLine(ref.toString()));
        Enumeration<RefAddr> addresses = ref.getAll();
        System.out.println(addresses.nextElement().getType());
        ref.add(1, new StringRefAddr("url", "duplicate"));
        while (addresses.hasMoreElements()) {
            System.out.print(addresses.nextElement().getType() + "/");
        }
        System.out.println();
        System.out.println(ref.get("url").getContent() + ":" + ref.get("missing")
                + ":" + ((RefAddr) ref.remove(1)).getContent());

        Reference copy = new Reference(ref.getClassName(), "other.Factory", "file:/other");
        for (Enumeration<RefAddr> values = ref.getAll(); values.hasMoreElements();) {
            copy.add(values.nextElement());
        }
        System.out.println(ref.equals(copy) + ":" + copy.equals(ref) + ":"
                + ref.hashCode() + ":" + copy.hashCode());
        copy.add(0, (RefAddr) copy.remove(copy.size() - 1));
        System.out.println(ref.equals(copy) + ":" + ref.equals("different type"));
        MutableAddress address = new MutableAddress("key", "before");
        ReferenceWithFields subclass = new ReferenceWithFields(address);
        Reference clone = (Reference) subclass.clone();
        System.out.println(clone.getClass().getName() + ":" + clone.getClassName() + ":"
                + clone.getFactoryClassName() + ":" + clone.getFactoryClassLocation());
        System.out.println((clone.get(0) == address) + ":" + (clone.get("presented-key") == address)
                + ":" + clone.get("key") + ":" + clone.get(1).getContent());
        address.content = "updated";
        subclass.clear();
        System.out.println(subclass.size() + ":" + clone.size() + ":" + clone.get(0).getContent());
        System.out.println(new Reference("empty").size()
                + ":" + new Reference("single", address).size());
    }

    private static void addresses() {
        MutableAddress custom = new MutableAddress("key", "value");
        RefAddr string = new StringRefAddr("key", "value");
        System.out.println(custom.equals(string) + ":" + string.equals(custom)
                + ":" + custom.hashCode() + ":" + string.hashCode() + ":" + singleLine(string.toString()));
        System.out.println(new StringRefAddr("key", null).equals(new StringRefAddr("key", null))
                + ":" + new StringRefAddr("key", null).equals(string));
        byte[] bytes = { 0, 1, -1, 10, 0 };
        BinaryRefAddr ranged = new BinaryRefAddr("bytes", bytes, 1, 3);
        BinaryRefAddr whole = new BinaryRefAddr("bytes", new byte[] { 1, -1, 10 });
        bytes[1] = 99;
        System.out.println(Arrays.toString((byte[]) ranged.getContent()) + ":" + ranged.equals(whole)
                + ":" + ranged.hashCode() + ":" + singleLine(ranged.toString()));
        ((byte[]) whole.getContent())[1] = 0;
        System.out.println(ranged.equals(whole) + ":" + ranged.equals(string));
        byte[] longAddress = new byte[33];
        longAddress[31] = -2;
        longAddress[32] = 99;
        System.out.println(singleLine(new BinaryRefAddr("long", longAddress).toString()));
        try {
            new BinaryRefAddr("bad", bytes, 0, -1);
        } catch (NegativeArraySizeException failure) {
            System.out.println(failure.getClass().getName());
        }
    }

    private static void exceptions() throws Exception {
        try {
            Referenceable invalid = () -> { throw new NamingException("unresolved"); };
            invalid.getReference();
        } catch (NamingException failure) {
            System.out.println(failure.getExplanation() + ":" + failure.getCause()
                    + ":" + failure.getResolvedName() + ":" + failure.getRemainingName());
            NameParts resolved = new NameParts("root");
            failure.setResolvedName(resolved);
            failure.setRemainingName(new NameParts("first"));
            resolved.add("external");
            failure.appendRemainingName(null);
            failure.appendRemainingName(new NameParts("second"));
            failure.setResolvedObj("entry");
            Throwable error = failure;
            RuntimeException root = new RuntimeException("root cause");
            failure.setRootCause(root);
            failure.setRootCause(failure);
            System.out.println(failure.getResolvedName() + ":" + failure.getRemainingName() + ":"
                    + failure.getResolvedObj() + ":" + (error.getCause() == root));
            System.out.println(error.toString());
            System.out.println(failure.toString(true));
            System.out.println((error.initCause(new IllegalStateException("reset cause")) == error)
                    + ":" + failure.getRootCause().getMessage());
            try {
                failure.appendRemainingName(new NameParts("!"));
            } catch (IllegalArgumentException invalid) {
                System.out.println(invalid.getClass().getName() + ":" + invalid.getMessage());
            }
            try {
                error.initCause(null);
            } catch (IllegalStateException initialized) {
                System.out.println(initialized.getClass().getName());
            }
        }
        NamingException fresh = new NamingException();
        fresh.appendRemainingName(new NameParts("only"));
        fresh.setRemainingName(null);
        System.out.println(fresh.getRemainingName() + ":" + fresh.getExplanation());
    }

    private static void metadata() throws Exception {
        System.out.println(Referenceable.class.isInterface() + ":"
                + Referenceable.class.getDeclaredMethod("getReference").getExceptionTypes()[0].getName()
                + ":" + Reference.class.getDeclaredMethod("getAll").getGenericReturnType().getTypeName());
        System.out.println(Reference.class.getDeclaredField("addrs").getType().getName() + ":"
                + (Serializable.class.isAssignableFrom(RefAddr.class))
                + ":" + Name.class.getDeclaredMethod("add", String.class).getExceptionTypes()[0].getName());
        System.out.println(Reference.class.getDeclaredField("serialVersionUID").getType().getName()
                + ":" + Name.class.getField("serialVersionUID").getLong(null));
    }

    public static void main(String[] args) throws Exception {
        references(new DataSourceLike());
        addresses();
        exceptions();
        metadata();
    }
}
