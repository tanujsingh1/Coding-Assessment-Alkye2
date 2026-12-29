import React from "react";
export default function Landscape() {
  return (
    <svg
      aria-hidden="true"
      viewBox="0 0 480 134"
      width="100%"
      style={{ display: "block" }}
    >
      <defs>
        <linearGradient id="sky" x2="0" y2="1">
          <stop stopColor="#f9dfbe" />
          <stop offset="1" stopColor="#fff4d8" />
        </linearGradient>
        <path
          id="pine"
          d="M0 0l-6 16 3-1-6 13 5-2-8 15 10-2v7h4v-7l10 2-8-15 5 2-6-13 3 1Z"
        />
      </defs>
      <path fill="url(#sky)" d="M0 0h480v134H0z" />
      <circle cx="297" cy="62" r="32" fill="#f49260" />
      <path
        fill="#d2c5aa"
        d="M0 72L89 31 168 70 205 53 265 84 349 48 399 70 480 30V134H0Z"
      />
      <path
        fill="#91b4a3"
        d="M0 20L52 48 76 45 141 79 194 65 270 96 341 73 375 77 480 23V134H0Z"
      />
      <path fill="#518f82" d="M0 54Q80 48 163 91T322 97L480 48V134H0Z" />
      <path
        fill="#256960"
        d="M0 63Q60 94 116 95T250 134H0M480 60L335 105 208 134H480Z"
      />
      <g fill="#114b46">
        <path d="M0 100L190 134H0M480 81L300 134H480Z" />
        {Array.from({ length: 52 }, (_, i) => {
          const x = i * 10,
            h =
              Math.max(0, Math.abs(x - 230) - 70) *
              (0.08 + 0.24 * Math.sin(i * 71) ** 2);
          return (
            <use
              key={i}
              href="#pine"
              transform={`translate(${x} ${136 - h - Math.max(0, Math.abs(x - 230) - 70) * 0.19}) scale(${h / 43})`}
            />
          );
        })}
      </g>
      <path
        d="M186 32q6 0 9 5 2-6 9-7m5-9q4 0 6 3 2-4 6-4m-2 23q4 0 6 3 2-4 6-4"
        fill="none"
        stroke="#355952"
        strokeWidth="1.6"
      />
    </svg>
  );
}
