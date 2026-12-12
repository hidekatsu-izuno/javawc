import java.io.InputStream;
import java.lang.invoke.MethodHandles;
import java.util.Arrays;

public final class HiddenMemberClassesProbe {
    static int initialized;

    public static class Parent {
        public static class Inherited {}
    }

    private static byte[] body() throws Exception {
        try (InputStream input = HiddenMemberClassesProbe.class.getResourceAsStream("/hidden-member-classes.bin")) {
            return input.readAllBytes();
        }
    }

    public static void main(String[] args) throws Exception {
        Class<?> hidden = MethodHandles.lookup().defineHiddenClass(body(), false).lookupClass();
        Class<?> other = MethodHandles.lookup().defineHiddenClass(body(), false).lookupClass();
        Class<?>[] declared = hidden.getDeclaredClasses();
        Class<?>[] inherited = hidden.getClasses();
        Class<?> member = Class.forName("HiddenMemberClassesBody$Member", false, hidden.getClassLoader());
        System.out.println(hidden.isHidden() + ":" + (other != hidden) + ":" + (member == declared[0])
                + ":" + (member == other.getDeclaredClasses()[0]) + ":" + initialized);
        System.out.println(Arrays.toString(declared) + ":" + Arrays.toString(inherited));
        Class.forName(member.getName(), true, hidden.getClassLoader());
        System.out.println("initialized:" + initialized);
    }
}

class HiddenMemberClassesBody extends HiddenMemberClassesProbe.Parent {
    public static class Member { static { HiddenMemberClassesProbe.initialized++; } }
}
