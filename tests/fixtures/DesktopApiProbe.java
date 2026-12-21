import java.lang.reflect.*;
import java.util.*;

public class DesktopApiProbe {
    static String types(Class<?>[] classes) {
        StringBuilder names = new StringBuilder();
        for (Class<?> t : classes) names.append(t.getName()).append(" ");
        return names.toString().trim();
    }

    public static void main(String[] args) throws Exception {
        for (String name : args) {
            Class<?> type;
            try {
                type = Class.forName("java.awt.desktop." + name);
            } catch (ClassNotFoundException e) {
                System.out.println(name + " absent");
                continue;
            }
            System.out.println(name + " " + type.isInterface() + " " + type.isEnum()
                    + " " + (type.getSuperclass() == null ? "-" : type.getSuperclass().getName())
                    + " " + types(type.getInterfaces()));
            List<String> members = new ArrayList<>();
            for (Constructor<?> ctor : type.getConstructors())
                members.add("new " + types(ctor.getParameterTypes()));
            for (Method m : type.getDeclaredMethods())
                if (Modifier.isPublic(m.getModifiers()))
                    members.add(Modifier.toString(m.getModifiers()) + " " + m.getReturnType().getName()
                            + " " + m.getName() + " " + types(m.getParameterTypes()));
            for (Field f : type.getDeclaredFields())
                if (Modifier.isPublic(f.getModifiers())) members.add("field " + f.getName());
            Collections.sort(members);
            for (String member : members) System.out.println(member.trim());
        }
    }
}
