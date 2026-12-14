package evolution;

import java.lang.invoke.LambdaConversionException;

public class LambdaEvolutionProbe {
    static Contract create() { return () -> "lambda"; }
    static Runnable tagged() { return (Runnable & Tag) () -> {}; }

    public static void main(String[] args) {
        Throwable cause = new Exception("source");
        System.out.println(new LambdaConversionException().getMessage());
        System.out.println(new LambdaConversionException("message").getMessage());
        System.out.println(new LambdaConversionException(cause).getMessage());
        System.out.println(new LambdaConversionException("message", cause).getCause() == cause);
        LambdaConversionException quiet = new LambdaConversionException("quiet", cause, false, false);
        quiet.addSuppressed(new Exception());
        System.out.println(quiet.getStackTrace().length + "/" + quiet.getSuppressed().length);
        for (int i = 0; i < 2; i++) {
            try {
                Contract target = create();
                System.out.println("created");
                System.out.println(target.value());
            } catch (LinkageError | InternalError error) {
                System.out.println(error);
                System.out.println(error.getCause());
            }
            try {
                tagged().run();
                System.out.println("ran");
            } catch (LinkageError | InternalError error) {
                System.out.println(error);
                System.out.println(error.getCause());
            }
        }
    }
}
