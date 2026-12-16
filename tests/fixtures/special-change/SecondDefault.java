// Added after the implementing classes and subinterfaces have been compiled.
interface SecondDefault {
    int unique();
    default int value() { return 22; }
}
