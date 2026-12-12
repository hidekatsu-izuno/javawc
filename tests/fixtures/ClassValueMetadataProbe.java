public class ClassValueMetadataProbe {
    public static void main(String[] args) throws Exception {
        Class<?> base = ClassValue.class;
        System.out.println(base.getModifiers());
        System.out.println(base.getTypeParameters()[0].getName());
        System.out.println(base.getDeclaredConstructor().getModifiers());
        for (String name : new String[] { "computeValue", "get", "remove" }) {
            System.out.println(base.getDeclaredMethod(name, Class.class).toGenericString());
        }
    }
}
