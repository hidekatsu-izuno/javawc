import javax.lang.model.SourceVersion;

public class SourceVersion25Probe {
    public static void main(String[] args) {
        System.out.println(SourceVersion.isKeyword("_", SourceVersion.RELEASE_8));
        System.out.println(SourceVersion.isKeyword("_", SourceVersion.RELEASE_9));
        System.out.println(SourceVersion.isName("a._", SourceVersion.RELEASE_8));
        System.out.println(SourceVersion.isName("a._", SourceVersion.RELEASE_9));
        System.out.println(SourceVersion.valueOf(Runtime.Version.parse("17.0.1-ea+3")));
        System.out.println(SourceVersion.RELEASE_17.runtimeVersion().feature());
        System.out.println(SourceVersion.RELEASE_5.runtimeVersion() == null);
    }
}
