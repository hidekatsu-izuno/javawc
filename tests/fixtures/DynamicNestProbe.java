import java.io.IOException;
import java.io.InputStream;
import java.lang.reflect.Field;

public final class DynamicNestProbe {
    public static int hostInitializations;
    public static int otherInitializations;

    private static final String HOST = "DynamicNestFixture";
    private static final String MEMBER = HOST + "$Member";
    private static final String OTHER = HOST + "$Other";

    private static final class Loader extends ClassLoader {
        private String unavailable;
        private int hostLoads;

        Loader(ClassLoader parent, String unavailable) {
            super(parent);
            this.unavailable = unavailable;
        }

        @Override
        protected Class<?> findClass(String name) throws ClassNotFoundException {
            if (name.equals(unavailable)) throw new ClassNotFoundException(name);
            if (name.equals(HOST)) hostLoads++;
            try (InputStream input = DynamicNestProbe.class.getResourceAsStream("/" + name + ".bin")) {
                if (input == null) throw new ClassNotFoundException(name);
                byte[] bytes = input.readAllBytes();
                return defineClass(name, bytes, 0, bytes.length);
            } catch (IOException failure) {
                throw new ClassNotFoundException(name, failure);
            }
        }
    }

    private static final class ArchivedMember {}

    private static boolean contains(Class<?>[] classes, Class<?> target) {
        for (Class<?> candidate : classes) if (candidate == target) return true;
        return false;
    }

    public static void main(String[] args) throws Exception {
        System.out.println("archive:" + (ArchivedMember.class.getNestHost() == DynamicNestProbe.class)
                + ":" + contains(DynamicNestProbe.class.getNestMembers(), ArchivedMember.class)
                + ":" + ArchivedMember.class.isNestmateOf(DynamicNestProbe.class));
        System.out.println("singletons:" + (int.class.getNestHost() == int.class)
                + ":" + (String[].class.getNestMembers()[0] == String[].class)
                + ":" + int.class.isNestmateOf(int.class)
                + ":" + int.class.isNestmateOf(null) + ":" + String[].class.isNestmateOf(null));
        try {
            Object.class.isNestmateOf(null);
            throw new AssertionError("Expected a null nestmate check to fail");
        } catch (NullPointerException expected) {
            System.out.println("null nestmate");
        }

        ClassLoader parent = DynamicNestProbe.class.getClassLoader();
        Loader loader = new Loader(parent, null);
        Class<?> member = loader.loadClass(MEMBER);
        System.out.println("before host query:" + member.isNestmateOf(int.class) + ":" + loader.hostLoads);
        Class<?> host = member.getNestHost();
        Class<?>[] members = member.getNestMembers();
        Class<?> other = loader.loadClass(OTHER);
        System.out.println("dynamic:" + (host == loader.loadClass(HOST)) + ":" + loader.hostLoads
                + ":" + (members[0] == host) + ":" + members.length
                + ":" + contains(members, member) + ":" + contains(members, other)
                + ":" + member.isNestmateOf(other));
        members[0] = null;
        System.out.println("fresh array:" + (member.getNestMembers()[0] == host));
        System.out.println("initialization after queries:" + hostInitializations + ":" + otherInitializations);

        Object receiver = host.getConstructor().newInstance();
        Field field = host.getDeclaredField("secret");
        System.out.println("private reflection:" + member.getMethod("touch", Field.class, Object.class)
                .invoke(null, field, receiver));
        System.out.println("private bytecode:" + member.getMethod("direct", Object.class).invoke(null, receiver));

        Loader delegated = new Loader(loader, null);
        Class<?> splitMember = delegated.findClass(MEMBER);
        System.out.println("split loader:" + (delegated.loadClass(HOST) == host)
                + ":" + (splitMember.getNestHost() == splitMember) + ":" + splitMember.isNestmateOf(host));
        Loader unrelated = new Loader(parent, null);
        Class<?> unrelatedMember = unrelated.loadClass(MEMBER);
        System.out.println("separate loaders:" + unrelatedMember.isNestmateOf(member)
                + ":" + unrelatedMember.getMethod("touch", Field.class, Object.class).invoke(null, field, receiver));

        Loader missingHost = new Loader(parent, HOST);
        Class<?> orphan = missingHost.loadClass(MEMBER);
        System.out.println("missing host:" + (orphan.getNestHost() == orphan));
        missingHost.unavailable = null;
        System.out.println("resolved host stays fixed:" + (orphan.getNestHost() == orphan));
        Loader missingMember = new Loader(parent, OTHER);
        try {
            Class<?>[] incomplete = missingMember.loadClass(HOST).getNestMembers();
            System.out.println("missing member:" + incomplete.length);
        } catch (LinkageError failure) {
            System.out.println("missing member:" + failure.getClass().getSimpleName());
        }
    }
}
