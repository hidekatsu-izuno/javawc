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

class MissingSignature {
    static { System.out.println("unexpected initialization"); }
    public Missing unused() { return null; }
    public static void main(String[] args) { System.out.println("unexpected launch"); }
}

class MissingArray {
    public void unused(Missing[][] values) {}
    public static void main(String[] args) {}
}

class MissingChecked extends Exception {}
class MissingThrows {
    public void unused() throws MissingChecked {}
    public static void main(String[] args) {}
}

class SignatureBase {
    public void unused(Missing arg) {}
}

class Declared extends SignatureBase {
    public static void main(String[] args) { System.out.println("declared"); }
}

class Fallback {
    private void unused(Missing arg) {}
    static void main() { System.out.println("unexpected launch"); }
}

class ConstructorTypes {
    public ConstructorTypes() {}
    private ConstructorTypes(Missing arg) {}
    public void main(String[] args) { System.out.println("unexpected launch"); }
}

class StaticConstructorTypes {
    public StaticConstructorTypes(Missing arg) {}
    public static void main(String[] args) { System.out.println("static"); }
}

class Resolved {
    static { System.out.println("unexpected initialization"); }
}

class PresentSignature {
    public Resolved[][] unused(Resolved arg) { return null; }
    public java.util.List<Missing> generic() { return null; }
    public static void main(String[] args) { System.out.println("present"); }
}

class MainBase {
    public static void main(String[] args) { System.out.println("inherited"); }
}

interface BrokenContract {
    void unused(Missing arg);
}

abstract class InheritedBeforeContract extends MainBase implements BrokenContract {}

abstract class OnlyContract implements BrokenContract {}

class TransitiveSignature {
    public MissingParent unused() { return null; }
    public static void main(String[] args) { System.out.println("unexpected launch"); }
}

class Intermediate extends MissingParent {}

class DeepSignature {
    public Intermediate unused() { return null; }
    public static void main(String[] args) { System.out.println("unexpected launch"); }
}

abstract class BrokenParent implements BrokenContract {}
abstract class InheritedBrokenContract extends BrokenParent {}
