package launch;

class Missing {}
interface MissingContract {}

class MissingParent extends Missing {
    static { System.out.println("unexpected initialization"); }
    public static void main(String[] args) {}
}

class MissingInterface implements MissingContract {
    public static void main(String[] args) {}
}

class Unused {
    static Missing field;
    private static Missing[] unused(Missing value) { return null; }
    public static void main(String[] args) { System.out.println("launched"); }
}
