# Engineering principles

## Specify before building

- A change to what wtctl does is written down and agreed before any code is
  written. wtctl uses [OpenSpec](https://github.com/Fission-AI/OpenSpec) for
  this.
- The maintainer reviews every change.

## The code is the documentation

- The code is the best description of how wtctl works. Documentation records
  only what the code cannot say.
- Guidance for coding agents is kept short. Design decisions are not recorded
  there.

## Tests earn their place

- Too many tests do not make a product good. A test is added only when it
  makes wtctl more correct, or easier to understand and maintain.
- Trivial code is not tested, and one path is not tested several times over.
- A test is never written only to raise coverage.
