import java.io.InputStream;
import java.lang.invoke.MethodHandles;

public final class DefinedHiddenClassAnnotationProbe {
    public static void main(String[] args) throws Exception {
        byte[] bytes;
        try (InputStream input = DefinedHiddenClassAnnotationProbe.class.getResourceAsStream("/class-annotations.bin")) {
            bytes = input.readAllBytes();
        }
        Class<?> hidden = MethodHandles.lookup().defineHiddenClass(bytes, false).lookupClass();
        var inherited = hidden.getAnnotation(DefinedClassAnnotationProbe.InheritedMark.class);
        var fromArchive = DefinedClassAnnotationProbe.ArchiveBase.class
                .getAnnotation(DefinedClassAnnotationProbe.InheritedMark.class);
        var notes = hidden.getDeclaredAnnotationsByType(DefinedClassAnnotationProbe.Note.class);
        System.out.println(hidden.isHidden() + ":" + (inherited == fromArchive) + ":" + notes[0].value()
                + ":" + notes[1].value() + ":" + hidden.getAnnotations().length
                + ":" + hidden.isAnnotationPresent(DefinedClassAnnotationProbe.Notes.class));
    }
}

@DefinedClassAnnotationProbe.Note("hidden-first") @DefinedClassAnnotationProbe.Note("hidden-second")
class DefinedHiddenClassAnnotationBody extends DefinedClassAnnotationProbe.ArchiveBase {}
