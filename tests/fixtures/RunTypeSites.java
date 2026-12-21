public class RunTypeSites {
    public static void main(String[] args) {
        if (TypeSites.test("text") != 1 || TypeSites.test(null) != 0 || TypeSites.test(new Object()) != -1)
            throw new AssertionError();
    }
}
