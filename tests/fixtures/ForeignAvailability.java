public class ForeignAvailability {
    public static void main(String[] args) {
        for (String name: args) {
            try {
                Class<?> c = Class.forName(name);
                System.out.println(c.getName() + " " + c.isInterface());
            } catch (ClassNotFoundException e) {
                System.out.println("absent");
            }
        }
    }
}
